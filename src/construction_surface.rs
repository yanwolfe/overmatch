//! Construction surfaces, view only: one two-lane material, shared by every construction but those of
//! a kind drawn in limbs. Such a kind brings its bark, and the picture of its twigs if it holds any
//! ([`OwnSurface`]), and wears a copy with the bark for its primary pack ([`own`]), over fresh wood of the
//! kind's own colour (`construction_wood.wesl`). `materials/visuals.ron`
//! declares both palette lanes and their physical repeats; each substance names its visual.
//! Meshes always carry their lane in UV1.x and their hole tag in UV1.y. Graybox face membership
//! and top tangent are prototype data; destruction elements carry an authored surface frame.
//! The material's vertex stage converts face units to metres under the instance transform.
//! A holed construction wears its own alpha-masked copy of the one it wore, with its hole table
//! bound.
//!
//! Face UVs are `(p dot t, -p dot (n cross t))`, one face unit per cube edge on a graybox,
//! asset metres on an element mesh. The vertex stage multiplies those lanes by the world
//! lengths of the transformed tangent and bitangent, respectively. Each pack's sourced
//! metres per repeat then sets texture scale; anisotropic repeated sampling and OpenGL
//! normal maps use that same frame. The shared material is opaque; a cut-out and a holed copy
//! enable the discard path in both the main pass and the prepass used for shadows.

use std::path::Path;

use bevy::math::Affine2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::{ShaderDefVal, ShaderRef};

use crate::assets::{PresentationLoads, require_text};
use crate::checked::{Albedo, Fraction, Positives, Tint};
use crate::provenance::Sourced;
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};
use crate::world::{MapEncoding, MapTiling, required_map};

/// The constructions' material: bevy's `StandardMaterial` carrying the primary palette lane pack and every lighting
/// parameter, extended with [`Surface`] (the secondary palette lane pack).
pub(crate) type ConstructionMaterial = ExtendedMaterial<StandardMaterial, Surface>;

/// The vertex stage (face units to metres) and the fragment (the secondary swap, a hole, a twig,
/// pressed wood), one file.
const SHADER: &str = "shaders/construction_surface.wesl";

/// The prepass fragment: what a [`holed`], a [`cut_out`] and a [`pressed`] material discard. Bevy runs it
/// for those alone, or for every one where the GPU cannot turn depth clipping off for the shadow pass.
const PREPASS_SHADER: &str = "shaders/construction_surface_prepass.wesl";

/// The two lanes the construction shader binds; visuals.ron names their current maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
pub(crate) enum SurfaceLane {
    Primary,
    Secondary,
}
impl SurfaceLane {
    fn index(self) -> usize {
        match self {
            Self::Primary => 0,
            Self::Secondary => 1,
        }
    }
}

/// How constructions wear a visual of maps.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Worn {
    lane: SurfaceLane,
    /// What the picture's linear albedo is multiplied by: a scan holds the light it was taken in.
    tint: Sourced<Tint>,
}

/// A declared maps visual, its physical repeat and [`Worn::tint`].
struct SurfacePack {
    visual: String,
    maps: String,
    authored_m: f32,
    tint: Vec3,
}
impl SurfacePack {
    fn uv_per_m(&self) -> f32 {
        1.0 / self.authored_m
    }
}
fn palette_of(text: &str) -> Result<[SurfacePack; 2], String> {
    let library = crate::tank_surface::VisualLibrary::parse(text)?;
    let mut lanes = [None, None];
    for (key, visual) in library.iter() {
        if let crate::tank_surface::Visual::Maps {
            maps,
            metres_per_repeat,
            construction: Some(Worn { lane, tint }),
            ..
        } = visual
        {
            let slot = &mut lanes[lane.index()];
            if slot.is_some() {
                return Err(format!(
                    "construction.lane {lane:?} is repeated at visual {key:?}; assign each construction lane once"
                ));
            }
            *slot = Some(SurfacePack {
                visual: key.to_owned(),
                maps: maps.clone(),
                authored_m: metres_per_repeat.0,
                tint: tint.0.0,
            });
        }
    }
    let [Some(primary), Some(secondary)] = lanes else {
        return Err("construction.lane is incomplete; declare one Maps visual for Primary and one for Secondary".to_owned());
    };
    Ok([primary, secondary])
}
/// Embedded: the bake and the server admit a dressing by its substances' lanes, and the server ships no
/// visual library.
fn palette() -> &'static [SurfacePack; 2] {
    static PALETTE: std::sync::LazyLock<[SurfacePack; 2]> = std::sync::LazyLock::new(|| {
        palette_of(include_str!("../assets/materials/visuals.ron"))
            .unwrap_or_else(|err| panic!("materials/visuals.ron: {err}"))
    });
    &PALETTE
}
pub(crate) fn lane_for_visual(key: &str) -> Result<SurfaceLane, String> {
    for lane in [SurfaceLane::Primary, SurfaceLane::Secondary] {
        if palette()[lane.index()].visual == key {
            return Ok(lane);
        }
    }
    Err(format!(
        "materials/visuals.ron visual {key:?} has no construction.lane; declare its palette lane"
    ))
}
/// [`Worn::tint`] of the visual `key`.
pub(crate) fn tint_for_visual(key: &str) -> Result<Vec3, String> {
    Ok(palette()[lane_for_visual(key)?.index()].tint)
}
pub(crate) fn lane_for_substance(name: &str) -> SurfaceLane {
    let registry = crate::substances::SubstanceRegistry::shipped_static();
    let key = registry.visual(name).unwrap_or_else(|| panic!("materials/materials.ron substance {name:?} has no visual; author a hard substance with its visual"));
    lane_for_visual(key).unwrap_or_else(|err| {
        panic!("materials/materials.ron substance {name:?} field visual: {err}")
    })
}

/// What a kind drawn in limbs brings beside the shared material, each a path under the asset root
/// without its ending. Kinds that bring the same wear one material.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct OwnSurface {
    /// The pack of its bark, `<bark>_diff.ktx2`, `<bark>_nor_gl.ktx2` and `<bark>_arm.ktx2`, the limb
    /// running up the picture, and `<bark>.ron` ([`Bark`]).
    pub(crate) bark: String,
    /// The picture its twigs are cut along, `<twigs>.ktx2`, one channel of coverage, and
    /// `<twigs>.ron` ([`TwigPicture`]); `None` for limbs that hold none.
    pub(crate) twigs: Option<String>,
}

/// What is stated of a bark's pack, and of the wood under it.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Bark {
    /// Across the limb and along it: a pack need not be square.
    metres_per_repeat: Sourced<Positives>,
    /// The kind's wood: a sawn face of it, dry and lit whole. A break shows it darker ([`own`]).
    wood_linear: Sourced<Albedo>,
    /// How far across the picture rods lie side by side, m, and how wide each is; `None` where it shows one limb's
    /// bark.
    rods: Option<Sourced<Positives>>,
}

/// What a twig picture's generator states of it.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct TwigPicture {
    /// The coverage from which a sample is kept, at which each level before the far one keeps its sprays'
    /// shares. Never 0: a kite would be a solid leaf.
    cutoff: Sourced<Fraction>,
    /// The mip level from which on a texel holds the share of it that is kept.
    far_level: Sourced<u32>,
}

/// What `<path>.ron` states of the pictures beside it. Panics on a file that does not load: a picture
/// a dressing names is required, in-repo data (ADR-0011).
fn stated<T: serde::de::DeserializeOwned>(assets: &Path, path: &str) -> T {
    let file = assets.join(format!("{path}.ron"));
    let text = require_text(&file, "restore it, or name another picture in the dressing");
    crate::provenance::from_shipped_str(&file.display().to_string(), &text)
        .unwrap_or_else(|err| panic!("{err}"))
}

/// Laid out as `assets/shaders/construction_bindings.wesl` declares it.
#[derive(ShaderType, Reflect, Debug, Clone, Default)]
pub(crate) struct SurfaceParams {
    /// The secondary pack's repeats per metre.
    pub secondary_per_m: f32,
    /// [`TwigPicture::cutoff`] and [`TwigPicture::far_level`]; 0 on a material no twig wears.
    pub twig_cutoff: f32,
    pub twig_far_level: u32,
    /// How a twig is lit ([`crate::vfx::construction_twigs`]).
    pub twig_lean: f32,
    pub twig_roughness: f32,
    /// 1 where the primary pack is a kind's own bark ([`own`]), over its wood; 0 on the shared material.
    pub barked: u32,
    /// How split wood is drawn ([`crate::vfx::construction_wood`]).
    pub wood_roughness: f32,
    pub fibre_m: f32,
    pub fibre_run_m: f32,
    pub fibre_shade: f32,
    pub fibre_relief: f32,
    pub finer_run: f32,
    pub finer_wide: f32,
    pub finer_counts: f32,
    pub stave_size: f32,
    pub stave_relief: f32,
    pub groove_shade: f32,
    pub darkest: f32,
    /// [`Worn::tint`] of the primary pack and of the secondary; none on a kind's own bark.
    pub primary_tint: Vec3,
    pub secondary_tint: Vec3,
    /// The kind's wood as a break shows it ([`own`]); black on the shared material, which draws none.
    pub wood: Vec3,
    /// 1 on a piece that a sole has pressed ([`pressed`]).
    pub pressed: u32,
    /// [`Bark::rods`]; 0 where there are none.
    pub rods: Vec2,
    /// The primary lane's visual's break records, then the secondary's
    /// ([`crate::construction::view::break_params`]).
    pub breaks: [Vec4; 6],
}

/// The secondary half of [`ConstructionMaterial`]: the secondary palette lane pack's three maps and
/// their scale, and a kind's twig picture. Bindings start at 100, bevy's convention for a material
/// extension, clear of the `StandardMaterial` slots.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Surface {
    #[uniform(100)]
    pub params: SurfaceParams,
    #[texture(101)]
    #[sampler(102)]
    pub secondary_albedo: Handle<Image>,
    /// NO SAMPLER OF ITS OWN, and neither has the ARM or the twig picture: all read through the
    /// albedo's, which addresses and filters as theirs would (`construction_twigs.wesl` picks the
    /// twigs' level itself). Every sampler a material declares counts against the 16 a stage gets on
    /// Metal and DX12 resource-binding tier 1.
    #[texture(103)]
    pub secondary_normal: Handle<Image>,
    #[texture(104)]
    pub secondary_arm: Handle<Image>,
    /// The construction's hole table ([`crate::construction::view::hole_table`]), or [`no_holes`] where
    /// no chunk of it has a hole. The opaque variant never reads it; a [`cut_out`] one does.
    #[storage(105, read_only)]
    pub holes: Handle<ShaderBuffer>,
    /// The kind's twig picture ([`OwnSurface::twigs`]), read only at a twig; `None` on a material no
    /// twig wears.
    #[texture(106)]
    pub twigs: Option<Handle<Image>>,
    /// Where soles have been on a fallen piece ([`crate::construction::view::pressed`]); its `no_soles` where none has,
    /// which nothing reads.
    #[storage(107, read_only)]
    pub pressed: Handle<ShaderBuffer>,
    /// The terrain shadow ([`TerrainShadow`]).
    #[texture(150, sample_type = "float", filterable = false)]
    pub terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub terrain_shadow: TerrainShadowUniform,
}

impl MaterialExtension for Surface {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        PREPASS_SHADER.into()
    }

    fn specialize(
        _pipeline: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        assert!(
            layout.0.contains(Mesh::ATTRIBUTE_UV_1),
            "every construction mesh carries its authored palette lane and hole tag in UV1"
        );
        // The twigs are cut out sample by sample (`construction_twigs.wesl`). Told to every variant,
        // as [`PREPASS_SHADER`] can run on an opaque one, and to both stages, as a module is composed
        // whole for either.
        let samples = descriptor.multisample.count;
        assert!(
            matches!(samples, 1 | 2 | 4),
            "construction_twigs.wesl places the samples of the counts `MsaaLevel` offers, not {samples}"
        );
        let count = ShaderDefVal::UInt("MULTISAMPLE_COUNT".into(), samples);
        descriptor.vertex.shader_defs.push(count.clone());
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(count);
        }
        Ok(())
    }
}

/// The table of constructions without a hole, whatever their chunks: one empty record, as a storage
/// binding holds at least one.
pub(crate) fn no_holes() -> ShaderBuffer {
    ShaderBuffer::from(vec![Vec4::ZERO])
}

/// `worn` for one construction with holes, its `table` bound (module doc). Alpha-masked at a cutoff
/// of 0, which no alpha falls below: the mask only makes bevy build the variant that may discard,
/// in the main pass and in the shadow pass.
pub(crate) fn holed(
    worn: &ConstructionMaterial,
    table: Handle<ShaderBuffer>,
) -> ConstructionMaterial {
    let mut holed = worn.clone();
    holed.base.alpha_mode = AlphaMode::Mask(0.0);
    holed.extension.holes = table;
    holed
}

/// `worn` for one fallen piece that soles have been on, their `table` bound: the variant that may discard, over
/// `worn`'s own holes.
pub(crate) fn pressed(
    worn: &ConstructionMaterial,
    table: Handle<ShaderBuffer>,
) -> ConstructionMaterial {
    let mut pressed = holed(worn, worn.extension.holes.clone());
    pressed.extension.params.pressed = 1;
    pressed.extension.pressed = table;
    pressed
}

/// `worn` for constructions that hold twigs: the variant that may discard, over `worn`'s own table,
/// culling nothing, since a kite is drawn once and seen from both sides.
pub(crate) fn cut_out(worn: &ConstructionMaterial) -> ConstructionMaterial {
    let mut cut_out = holed(worn, worn.extension.holes.clone());
    cut_out.base.cull_mode = None;
    cut_out
}

/// `shared` for the constructions of the kinds that bring `brings`, whose files lie under `assets`: their
/// bark in the primary lane, and a [`cut_out`] along their twig picture if they bring one. No brick meets
/// the bark there: `construction::view::Dressing::resolve` refuses a kind that holds one.
pub(crate) fn own(
    shared: &ConstructionMaterial,
    brings: &OwnSurface,
    assets: &Path,
    server: &AssetServer,
    loads: &mut PresentationLoads,
) -> ConstructionMaterial {
    let bark: Bark = stated(assets, &brings.bark);
    let mut worn = shared.clone();
    let per_m = bark.metres_per_repeat.0.0.recip();
    worn.base = primary_half(server, loads, &brings.bark, per_m);
    worn.extension.params.barked = 1;
    worn.extension.params.primary_tint = Vec3::ONE;
    worn.extension.params.rods = bark.rods.as_ref().map_or(Vec2::ZERO, |rods| rods.0.0);
    worn.extension.params.wood = bark.wood_linear.0.0 * crate::vfx::construction_wood().split_light;
    let Some(twigs) = &brings.twigs else {
        return worn; // Solid wood, opaque as the shared material is.
    };
    let picture: TwigPicture = stated(assets, twigs);
    worn.extension.params.twig_cutoff = picture.cutoff.0.0;
    worn.extension.params.twig_far_level = picture.far_level.0;
    worn.extension.twigs = Some(required_map(
        server,
        loads,
        &format!("{twigs}.ktx2"),
        MapEncoding::Linear,
        MapTiling::Repeat,
    ));
    cut_out(&worn)
}

/// The file of one `map` of the pack `maps` names.
fn map_file(maps: &str, map: &str) -> String {
    format!("{maps}_{map}.ktx2")
}

/// The pack `maps` names: its colour, its normals, and its occlusion, roughness and metal.
fn pack(server: &AssetServer, loads: &mut PresentationLoads, maps: &str) -> [Handle<Image>; 3] {
    [
        ("diff", MapEncoding::Srgb),
        ("nor_gl", MapEncoding::Linear),
        ("arm", MapEncoding::Linear),
    ]
    .map(|(map, encoding)| {
        let file = map_file(maps, map);
        required_map(server, loads, &file, encoding, MapTiling::Repeat)
    })
}

/// The standard half of a [`ConstructionMaterial`]: the pack `maps` names in the primary lane, repeated
/// `per_m` times a metre along a face's `u` and `v`.
fn primary_half(
    server: &AssetServer,
    loads: &mut PresentationLoads,
    maps: &str,
    per_m: Vec2,
) -> StandardMaterial {
    let [albedo, normal, arm] = pack(server, loads, maps);
    StandardMaterial {
        base_color_texture: Some(albedo),
        // `nor_gl` is the OpenGL convention bevy reads (+Y green toward the image's top), so
        // no flip; `unit_box`'s tangents are built to the same convention.
        normal_map_texture: Some(normal),
        // glTF ORM packing, which Poly Haven's `arm` is: R ambient occlusion, G roughness,
        // B metallic, one image feeding both slots.
        occlusion_texture: Some(arm.clone()),
        metallic_roughness_texture: Some(arm),
        // DERIVED identity factors: the declared pack's ARM channels supply both values.
        perceptual_roughness: 1.0,
        metallic: 1.0,
        uv_transform: Affine2::from_scale(per_m),
        ..default()
    }
}

/// The material the constructions share: both packs' maps through the surface sampler (repeat,
/// trilinear, anisotropic), the primary scale on the standard half's `uv_transform`, the secondary's on
/// the extension's, under the world's terrain shadow.
pub(crate) fn material(
    server: &AssetServer,
    loads: &mut PresentationLoads,
    buffers: &mut Assets<ShaderBuffer>,
    terrain_shadow: &TerrainShadow,
) -> ConstructionMaterial {
    let [primary, secondary] = palette();
    let per_m = Vec2::splat(primary.uv_per_m());
    let base = primary_half(server, loads, &primary.maps, per_m);
    let [secondary_albedo, secondary_normal, secondary_arm] = pack(server, loads, &secondary.maps);
    let twig_look = crate::vfx::construction_twigs();
    let wood_look = crate::vfx::construction_wood();
    ConstructionMaterial {
        base,
        extension: Surface {
            params: SurfaceParams {
                secondary_per_m: secondary.uv_per_m(),
                twig_cutoff: 0.0,
                twig_far_level: 0,
                barked: 0,
                wood_roughness: wood_look.wood_roughness,
                fibre_m: wood_look.fibre_m,
                fibre_run_m: wood_look.fibre_run_m,
                fibre_shade: wood_look.fibre_shade,
                fibre_relief: wood_look.fibre_relief,
                finer_run: wood_look.finer_run,
                finer_wide: wood_look.finer_wide,
                finer_counts: wood_look.finer_counts,
                stave_size: wood_look.stave_size,
                stave_relief: wood_look.stave_relief,
                groove_shade: wood_look.groove_shade,
                darkest: wood_look.darkest,
                primary_tint: primary.tint,
                secondary_tint: secondary.tint,
                wood: Vec3::ZERO,
                pressed: 0,
                rods: Vec2::ZERO,
                twig_lean: twig_look.sky_lean,
                twig_roughness: twig_look.roughness,
                breaks: [primary, secondary]
                    .map(|pack| crate::construction::view::break_params(&pack.visual))
                    .concat()
                    .try_into()
                    .expect("two lanes of three records"),
            },
            secondary_albedo,
            secondary_normal,
            secondary_arm,
            holes: buffers.add(no_holes()),
            twigs: None,
            pressed: buffers.add(crate::construction::view::pressed::no_soles()),
            terrain_shadow_field: terrain_shadow.field.clone(),
            terrain_shadow: terrain_shadow.uniform,
        },
    }
}

/// The horizontal cube edge a graybox top's tangent runs along (prototype data, `map::BoxSurface`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
pub(crate) enum BoxAxis {
    X,
    Z,
}
impl BoxAxis {
    pub(crate) fn direction(self) -> Vec3 {
        match self {
            Self::X => Vec3::X,
            Self::Z => Vec3::Z,
        }
    }
}

/// A construction's view mesh: the unit cube its block transform scales, the collider's own shape, so
/// the drawn silhouette is the block's. Each face carries its own frame: outward normal `n`, tangent
/// `t` (the image's right, `u` increasing) and image-up `b = n × t` (tangent `w = +1`), with
/// `uv = (p·t, −p·b)` at every corner `p` — one unit per cube edge, `v` increasing down the image.
/// That is the frame bevy's normal mapping reads (`B = w · N × T`, a `nor_gl` map's green toward
/// image-up), and the one the vertex stage rescales to metres (module doc).
///
/// Walls use the upright image convention; the top tangent's cube edge and every face's lane are
/// authored. The corners are `n ± t ± b` halved, so a face is the cube's own only while its frame
/// runs along the cube's edges: [`BoxAxis`] admits no other top tangent.
///
/// Its vertex layout is a construction's own (`construction::view::Faces`), white where that is
/// tinted, so that one specimen warms the pipelines of both ([`crate::warm_up`]).
pub(crate) fn unit_box(top_tangent: BoxAxis, lanes: &[SurfaceLane; 6]) -> Mesh {
    // (outward normal, tangent). A wall's tangent is `Y × n`, which makes its image-up `+Y`.
    let faces = [
        (Vec3::X, Vec3::Y.cross(Vec3::X)),
        (Vec3::NEG_X, Vec3::Y.cross(Vec3::NEG_X)),
        (Vec3::Z, Vec3::Y.cross(Vec3::Z)),
        (Vec3::NEG_Z, Vec3::Y.cross(Vec3::NEG_Z)),
        (Vec3::Y, top_tangent.direction()),
        // The bottom sits in the ground skirt and is never seen; any frame in its plane serves.
        (Vec3::NEG_Y, Vec3::X),
    ];
    let mut packs = Vec::new();
    let (mut positions, mut normals, mut tangents, mut uvs, mut indices) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for ((n, t), lane) in faces.into_iter().zip(lanes) {
        let b = n.cross(t);
        let first = positions.len() as u16;
        // Counter-clockwise seen from outside: bottom-left, bottom-right, top-right, top-left.
        for (along, up) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = 0.5 * (n + along * t + up * b);
            positions.push(p.to_array());
            normals.push(n.to_array());
            tangents.push(t.extend(1.0).to_array());
            uvs.push([p.dot(t), -p.dot(b)]);
            packs.push([lane.index() as f32, 0.0]);
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    let colors = vec![[1.0_f32; 4]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, packs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U16(indices))
}

/// Mounted by `world` beside the ground's material, on every composition: `world`'s environment
/// spawn takes this material's asset store wherever it runs, and the plugin's render half is behind
/// the render app, which the dedicated server does not have.
pub(crate) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<ConstructionMaterial>::default());
}

#[cfg(test)]
pub(crate) mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    /// Fixture: a kind's own bark and twigs, their files written under `root`: the metres one repeat of
    /// the bark spans across its limb and along it, the first also a quarter as the red of its wood, and
    /// the coverage a twig is kept from, eight times that its picture's far level, `None` for a kind
    /// without twigs.
    pub(crate) fn brought(
        root: &Path,
        name: &str,
        (across, along): (f32, f32),
        cutoff: Option<f32>,
    ) -> OwnSurface {
        let own = OwnSurface {
            bark: format!("{name}/bark"),
            twigs: cutoff.map(|_| format!("{name}/twigs")),
        };
        std::fs::create_dir_all(root.join(name)).expect("a fixture folder");
        let write = |path: &str, text: String| {
            std::fs::write(root.join(format!("{path}.ron")), text).expect("a fixture file");
        };
        write(
            &own.bark,
            format!(
                "(metres_per_repeat: (({across:?}, {along:?}), Taste(\"a test's\")), \
                 wood_linear: (({:?}, 0.5, 0.25), Taste(\"a test's\")))",
                across / 4.0
            ),
        );
        if let (Some(twigs), Some(cutoff)) = (&own.twigs, cutoff) {
            write(
                twigs,
                format!(
                    "(cutoff: ({cutoff:?}, Resolution(\"a test's\")), \
                     far_level: ({}, Resolution(\"a test's\")))",
                    8.0 * cutoff
                ),
            );
        }
        own
    }

    /// EACH KIND DRAWN IN LIMBS WEARS ITS OWN BARK AND ITS OWN TWIGS: its bark in the primary lane at
    /// the metres its file states across the limb and along it, its twigs cut along its picture from
    /// the coverage that one's file states, its bared wood its file's colour split. One without twigs is
    /// opaque, as the shared material is: a fence costs no discard. The loading screen waits for every
    /// picture. Three kinds differ in all of it (fixture data). Mutants: the two repeats swapped; the
    /// walls' brick left on a trunk; every kind broken in one colour; a picture nothing waits for; solid
    /// wood cut out.
    #[test]
    fn a_kind_wears_its_own_bark_and_twigs() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Image>();
        let server = app.world().resource::<AssetServer>().clone();
        let mut loads = PresentationLoads::default();
        let shared = material(
            &server,
            &mut loads,
            &mut Assets::default(),
            &TerrainShadow::default(),
        );
        let root = std::env::temp_dir().join(format!("overmatch-bark-{}", std::process::id()));
        let kinds = [
            ("one", (0.5, 2.0), Some(0.25)),
            ("other", (1.0, 0.75), Some(0.5)),
            ("solid", (2.0, 1.0), None),
        ];
        let worn = kinds.map(|(name, repeat, cutoff)| {
            let brings = brought(&root, name, repeat, cutoff);
            own(&shared, &brings, &root, &server, &mut loads)
        });
        std::fs::remove_dir_all(&root).expect("the fixture folder");

        for ((name, (across, along), cutoff), worn) in kinds.into_iter().zip(worn) {
            let (base, extension) = (&worn.base, &worn.extension);
            let one = base.uv_transform.transform_point2(Vec2::new(across, along));
            assert!(one.abs_diff_eq(Vec2::ONE, 1e-6), "{name}: {one}");
            assert_eq!(extension.params.barked, 1);
            let split_light = crate::vfx::construction_wood().split_light;
            let wood = Vec3::new(across / 4.0, 0.5, 0.25) * split_light;
            assert_eq!(extension.params.wood, wood, "{name}");
            assert_eq!(extension.params.twig_cutoff, cutoff.unwrap_or(0.0));
            let far_level = 8.0 * extension.params.twig_cutoff;
            assert_eq!(extension.params.twig_far_level as f32, far_level, "{name}");
            let cut = matches!(base.alpha_mode, AlphaMode::Mask(_));
            assert_eq!(cut, cutoff.is_some(), "{name}");
            assert_eq!(base.cull_mode.is_none(), cutoff.is_some(), "{name}");
            assert_eq!(extension.twigs.is_some(), cutoff.is_some(), "{name}");
            let barks = [
                (&base.base_color_texture, "bark_diff.ktx2"),
                (&base.normal_map_texture, "bark_nor_gl.ktx2"),
                (&base.occlusion_texture, "bark_arm.ktx2"),
                (&base.metallic_roughness_texture, "bark_arm.ktx2"),
            ];
            let twigs = cutoff.map(|_| (&extension.twigs, "twigs.ktx2"));
            for (map, file) in barks.into_iter().chain(twigs) {
                let map = map.clone().expect("a kind's own picture").untyped();
                let file = format!("{name}/{file}");
                assert!(loads.0.contains(&(file.clone(), map)), "{file}");
            }
        }
    }

    fn vec3s(mesh: &Mesh, attribute: bevy::mesh::MeshVertexAttribute) -> Vec<Vec3> {
        match mesh.attribute(attribute) {
            Some(VertexAttributeValues::Float32x3(values)) => {
                values.iter().copied().map(Vec3::from_array).collect()
            }
            other => panic!("{} is not Float32x3: {other:?}", attribute.name),
        }
    }

    /// Every vertex of `unit_box(ridge, &[SurfaceLane::Primary; 6])`: position, normal, tangent (xyz, w) and uv.
    fn corners(ridge: BoxAxis) -> Vec<(Vec3, Vec3, Vec4, Vec2)> {
        let mesh = unit_box(ridge, &[SurfaceLane::Primary; 6]);
        let positions = vec3s(&mesh, Mesh::ATTRIBUTE_POSITION);
        let normals = vec3s(&mesh, Mesh::ATTRIBUTE_NORMAL);
        let Some(VertexAttributeValues::Float32x4(tangents)) =
            mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
        else {
            panic!("the box carries Float32x4 tangents");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("the box carries Float32x2 uvs");
        };
        (0..positions.len())
            .map(|k| {
                (
                    positions[k],
                    normals[k],
                    Vec4::from_array(tangents[k]),
                    Vec2::from_array(uvs[k]),
                )
            })
            .collect()
    }

    /// THE FACE FRAME THE VERTEX STAGE RESCALES. The shader turns a face's UV into metres by
    /// multiplying `u` by the world length of the tangent and `v` by that of `w · n × t`, which is
    /// exact only if every corner's UV IS its position projected on those two axes, `v` downward.
    /// A mesh whose UV ran against its tangent would mirror the texture and turn its normal map's
    /// bumps into dents; one whose UV ran along another axis would stretch a face by the box's
    /// aspect.
    #[test]
    fn every_corner_uv_is_its_position_on_the_face_frame() {
        for ridge in [BoxAxis::X, BoxAxis::Z] {
            for (p, n, t, uv) in corners(ridge) {
                let b = t.w * n.cross(t.truncate());
                assert_eq!(uv, Vec2::new(p.dot(t.truncate()), -p.dot(b)), "corner {p}");
                assert_eq!(t.w, 1.0);
                if n == Vec3::Y {
                    assert_eq!(
                        t.truncate(),
                        ridge.direction(),
                        "the authored top tangent is preserved"
                    );
                }
                assert_eq!(t.truncate().dot(n), 0.0, "the tangent lies in the face");
            }
        }
    }

    /// THE SILHOUETTE IS THE COLLIDER'S. The block transform scales a `Collider::cuboid(1, 1, 1)`;
    /// the mesh it scales must be exactly that cube, every face drawn from outside (counter-clockwise
    /// about its outward normal) — a mesh one face short, or one wound inward, shows the player a
    /// construction the simulation does not have.
    #[test]
    fn the_box_is_the_unit_cube_wound_outward() {
        for top in [BoxAxis::X, BoxAxis::Z] {
            let mesh = unit_box(top, &[SurfaceLane::Primary; 6]);
            let positions = vec3s(&mesh, Mesh::ATTRIBUTE_POSITION);
            let normals = vec3s(&mesh, Mesh::ATTRIBUTE_NORMAL);
            assert!(
                positions.iter().all(|p| p.abs() == Vec3::splat(0.5)),
                "every corner is a corner of the unit cube",
            );
            let Some(Indices::U16(indices)) = mesh.indices() else {
                panic!("the box is indexed u16");
            };
            let mut faces = std::collections::BTreeSet::new();
            for triangle in indices.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|k| usize::from(triangle[k]));
                let n = normals[a];
                let winding = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
                assert!(winding.dot(n) > 0.0, "triangle {triangle:?} faces inward");
                assert!(
                    [a, b, c].iter().all(|&k| positions[k].dot(n) == 0.5),
                    "triangle {triangle:?} lies on its face",
                );
                faces.insert(n.to_array().map(|c| c as i32));
            }
            assert_eq!(
                (faces.len(), indices.len()),
                (6, 36),
                "six faces, two triangles each"
            );
        }
    }

    /// WALLS STAND, THE ROOF RUNS ALONG THE RIDGE. Bricks lie in horizontal courses only if every
    /// wall's image-up is world-up; the top face preserves its authored tangent independently
    /// of the box's proportions.
    #[test]
    fn side_faces_stand_upright_and_the_top_follows_its_axis() {
        for ridge in [BoxAxis::X, BoxAxis::Z] {
            for (_, n, t, _) in corners(ridge) {
                let b = t.w * n.cross(t.truncate());
                if n.y == 0.0 {
                    assert_eq!(
                        b,
                        Vec3::Y,
                        "the primary facing {n} stands its image upright"
                    );
                } else if n.y > 0.0 {
                    assert_eq!(
                        t.truncate(),
                        ridge.direction(),
                        "the secondary's boards run along the ridge"
                    );
                }
            }
        }
    }

    /// EVERY SHIPPED CONSTRUCTION MATERIAL HAS A PALETTE LANE. A client resolves a material's lane
    /// when it builds the view mesh, and the dedicated server builds none, so the
    /// shipped data is gated here: a material whose visual has no construction.lane would load on the
    /// server and refuse every client at map spawn.
    #[test]
    fn every_shipped_construction_material_has_a_lane() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/constructions");
        let mut checked = 0;
        for entry in std::fs::read_dir(&root).expect("assets/constructions is shipped") {
            let dir = entry.expect("a readable directory entry").path();
            let id = dir
                .file_name()
                .expect("a named entry")
                .to_string_lossy()
                .into_owned();
            let file = dir.join(format!("{id}.construction.ron"));
            if !file.exists() {
                continue; // A texture pack shares the directory and names no material.
            }
            let text = std::fs::read_to_string(&file).expect("a readable construction asset");
            let asset = crate::construction::schema::ConstructionAsset::from_ron(&text)
                .unwrap_or_else(|err| panic!("{}: {err}", file.display()));
            for material in &asset.materials {
                lane_for_substance(material);
                checked += 1;
            }
        }
        assert!(checked > 0, "a construction asset is shipped");
    }

    /// The shared shader requires exactly one declared maps visual per lane. A missing or
    /// duplicate assignment is a load refusal, never a material-name or orientation default.
    #[test]
    fn palette_assignments_are_complete_and_unique() {
        let visual = |key: &str, lane: &str| {
            format!(
                "{key:?}: Maps(maps: {key:?}, metres_per_repeat: (1.0, Fixture(\"ASSUMED fixture\")), construction: Some((lane: {lane}, tint: ((1.0, 1.0, 1.0), Fixture(\"as taken\")))), takes_paint: false),"
            )
        };
        let primary = visual("first", "Primary");
        let secondary = visual("second", "Secondary");
        assert!(palette_of(&format!("(visuals: {{{primary}{secondary}}})")).is_ok());
        for rows in [
            primary.clone(),
            format!("{primary}{}", visual("third", "Primary")),
        ] {
            let error = palette_of(&format!("(visuals: {{{rows}}})"))
                .err()
                .expect("bad palette must refuse");
            assert!(error.contains("construction.lane"), "{error}");
        }
    }

    /// What the shipped kinds bring of their own, each once.
    fn shipped_own() -> std::collections::BTreeSet<&'static OwnSurface> {
        crate::construction::tests::shipped_kinds()
            .filter_map(|kind| kind.dressing.brings())
            .collect()
    }

    /// The shipped picture `path`, loaded with bevy's own loader.
    fn shipped_picture(path: &str, is_srgb: bool) -> Image {
        use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
        let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(path);
        let bytes = std::fs::read(&full)
            .unwrap_or_else(|err| panic!("{} is not shipped: {err}", full.display()));
        assert!(
            bytes.len() > 4096,
            "{path} is {} bytes — a Git LFS POINTER, not the picture",
            bytes.len(),
        );
        ktx2_buffer_to_image(&bytes, CompressedImageFormats::BC, is_srgb)
            .unwrap_or_else(|err| panic!("{path} failed to transcode: {err:?}"))
    }

    /// THE SHIPPED MAPS ARE WHAT THE MATERIALS BIND. Each of the palette's six, 1024², and each of the
    /// three of every bark a shipped kind wears, is a real KTX2 (not a Git LFS pointer) that bevy's own
    /// loader transcodes, with a full mip chain, and a bark states its size: a map that fails to load
    /// leaves every construction undrawn while its collider stands, and one without mips shimmers at
    /// every range a tank sees a house from. Pinned against `CompressedImageFormats::BC`, as the
    /// terrain's maps are: the transcode target follows the caller's flags, not the test machine.
    #[test]
    fn the_shipped_construction_maps_are_mipmapped_ktx2() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let mut packs: Vec<&str> = (palette().iter()).map(|pack| pack.maps.as_str()).collect();
        for OwnSurface { bark, .. } in shipped_own() {
            stated::<Bark>(&assets, bark);
            packs.push(bark);
        }
        for maps in packs {
            let sizes = [("diff", true), ("nor_gl", false), ("arm", false)].map(|(map, srgb)| {
                let path = map_file(maps, map);
                let descriptor = shipped_picture(&path, srgb).texture_descriptor;
                let size = UVec2::new(descriptor.size.width, descriptor.size.height);
                assert_eq!(
                    descriptor.mip_level_count,
                    size.max_element().ilog2() + 1,
                    "{path} carries a full mip chain",
                );
                size
            });
            assert_eq!(sizes, [sizes[0]; 3], "{maps}: the size of its three maps");
        }
    }

    /// The share of the kite `corners` (foot, right, tip, left; v down) that one level of `side` × `side`
    /// texels keeps, read as `construction_twigs.wesl` reads it: that level alone, blended between its
    /// texels, repeating. What is at or above `cutoff` is kept, or on a far level, `None`, the share it holds.
    fn share_kept(coverage: &[u8], side: usize, corners: &[Vec2; 4], cutoff: Option<f32>) -> f32 {
        // Resolution: points over the box round the kite, spread by the golden ratio's two-dimensional
        // step, as `scripts/visuals/twig_picture.py` spreads its own. A lattice beats against the
        // texels and finds a thin spray's share up to 6 % off (MEASURED).
        const POINTS: u32 = 1 << 17;
        const STEP: bevy::math::DVec2 =
            bevy::math::DVec2::new(0.7548776662466927, 0.5698402909980532);
        let low = corners.iter().copied().fold(Vec2::MAX, Vec2::min);
        let high = corners.iter().copied().fold(Vec2::MIN, Vec2::max);
        let texel = |x: usize, y: usize| f32::from(coverage[(y % side) * side + x % side]) / 255.0;
        let (mut inside, mut kept) = (0_u32, 0.0_f64);
        for k in 0..POINTS {
            let across = (STEP * (f64::from(k) + 0.5)).fract().as_vec2();
            let point = low + across * (high - low);
            let next = corners.iter().cycle().skip(1);
            if !corners
                .iter()
                .zip(next)
                .all(|(&a, &b)| (b - a).perp_dot(point - a) <= 0.0)
            {
                continue;
            }
            // One whole repeat further on, where no texel's index is negative.
            let at = point * side as f32 - 0.5 + side as f32;
            let (x, y, part) = (at.x as usize, at.y as usize, at.fract());
            let column = |x| Vec2::new(texel(x, y), texel(x, y + 1));
            let read = column(x).lerp(column(x + 1), part.x);
            inside += 1;
            let held = read.x + (read.y - read.x) * part.y;
            kept += f64::from(cutoff.map_or(held, |cutoff| f32::from(held >= cutoff)));
        }
        (kept / f64::from(inside)) as f32
    }

    /// THE SHADER READS THE PARAMETERS THE CPU WRITES: same fields, same order, same types. Nothing else
    /// holds the two declarations together, so two numbers swapped on one side alone cut every twig at its
    /// roughness.
    #[test]
    fn the_parameters_are_laid_out_as_the_shader_reads_them() {
        use crate::vfx::gpu_layout_tests::{shader, typed_lanes, wgsl_lanes};
        let read = wgsl_lanes(&shader("construction_bindings.wesl"), "SurfaceParams");
        assert_eq!(typed_lanes::<SurfaceParams>(), read);
    }

    /// WHAT A BARE CROWN HIDES DOES NOT DEPEND ON DISTANCE. A shipped twig picture is one linear channel
    /// whose levels run down to [`LAST_LEVEL`], and each spray a shipped kite wears of it keeps on every
    /// one the share it keeps on level 0: of its samples at or above the cutoff, and from its far level on
    /// the mean of what its texels hold. Plainly averaged levels lose it (MEASURED): cut at the cutoff they
    /// keep a sixth of it at most at 64 texels, so a far crown would turn to glass, and as shares they lose
    /// up to 30 % at 32. A picture's chain ends where on a smaller level some spray could not hold its share.
    #[test]
    fn each_spray_of_a_twig_picture_keeps_its_share_at_every_level() {
        use bevy::render::render_resource::TextureFormat;
        // Resolution: the most texels a side the last level may have. The widest shipped picture spans
        // 10 m, so its texel is then a pixel of the finest view at 500 m (DERIVED), past which nobody
        // tells a crown's twigs apart.
        const LAST_LEVEL: u32 = 32;
        // A decision: nobody sees a far crown hide a fiftieth more or less than a near one. By
        // `share_kept`'s points the shipped pictures keep within 1.1 % (MEASURED).
        const TOLERANCE: f32 = 0.02;
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for twigs in shipped_own()
            .into_iter()
            .filter_map(|own| own.twigs.as_deref())
        {
            let image = shipped_picture(&format!("{twigs}.ktx2"), false);
            let descriptor = &image.texture_descriptor;
            assert_eq!(descriptor.format, TextureFormat::R8Unorm, "{twigs}");
            assert_eq!(descriptor.size.width, descriptor.size.height, "{twigs}");
            assert!(
                descriptor.size.width >> (descriptor.mip_level_count - 1) <= LAST_LEVEL,
                "{twigs} ends at its level {}",
                descriptor.mip_level_count,
            );
            let texels = image.data.as_deref().expect("a loaded picture's texels");
            let picture: TwigPicture = stated(&assets, twigs);
            let cutoff = Some(picture.cutoff.0.0);
            for spray in crate::construction::view::tests::sprays(twigs) {
                let mut levels = texels;
                let whole = share_kept(levels, descriptor.size.width as usize, &spray, cutoff);
                for level in 0..descriptor.mip_level_count {
                    let side = (descriptor.size.width >> level) as usize;
                    let near = level < picture.far_level.0;
                    let share = share_kept(levels, side, &spray, cutoff.filter(|_| near));
                    assert!(
                        (share / whole - 1.0).abs() <= TOLERANCE,
                        "{twigs}: the spray {spray:?} keeps {share:.4} of its kite on the level of \
                         {side} texels and {whole:.4} on level 0; remake the picture with \
                         scripts/visuals/twig_picture.py",
                    );
                    levels = &levels[side * side..];
                }
            }
        }
    }
}
