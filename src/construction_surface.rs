//! Construction surfaces, view only: one shared two-lane material. `materials/visuals.ron`
//! declares both palette lanes and their physical repeats; each substance names its visual.
//! Meshes always carry their lane in UV1.x and their hole tag in UV1.y. Graybox face membership
//! and top tangent are prototype data; destruction elements carry an authored surface frame.
//! The material's vertex stage converts face units to metres under the instance transform.
//! A holed construction wears its own alpha-masked copy with its hole table bound.
//!
//! Face UVs are `(p dot t, -p dot (n cross t))`, one face unit per cube edge on a graybox,
//! asset metres on an element mesh. The vertex stage multiplies those lanes by the world
//! lengths of the transformed tangent and bitangent, respectively. Each pack's sourced
//! metres per repeat then sets texture scale; anisotropic repeated sampling and OpenGL
//! normal maps use that same frame. The shared material is opaque; a holed copy enables
//! the discard path in both the main pass and the prepass used for shadows.

use bevy::math::Affine2;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use crate::assets::PresentationLoads;
use crate::terrain_shadow::{TerrainShadow, TerrainShadowUniform};
use crate::world::{MapEncoding, MapTiling, required_map};

/// The constructions' material: bevy's `StandardMaterial` carrying the primary palette lane pack and every lighting
/// parameter, extended with [`Surface`] (the secondary palette lane pack).
pub(crate) type ConstructionMaterial = ExtendedMaterial<StandardMaterial, Surface>;

/// The vertex stage (face units to metres) and the fragment (the secondary swap, a hole), one file.
const SHADER: &str = "shaders/construction_surface.wesl";

/// The prepass fragment, which bevy runs only for a [`holed`] material: a hole's discard.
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

/// A declared maps visual and its physical repeat.
struct SurfacePack {
    visual: String,
    maps: String,
    authored_m: f32,
}
impl SurfacePack {
    fn path(&self, map: &str) -> String {
        format!("{}_{map}.ktx2", self.maps)
    }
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
            construction_lane: Some(lane),
            ..
        } = visual
        {
            let slot = &mut lanes[lane.index()];
            if slot.is_some() {
                return Err(format!(
                    "construction_lane {lane:?} is repeated at visual {key:?}; assign each construction lane once"
                ));
            }
            *slot = Some(SurfacePack {
                visual: key.to_owned(),
                maps: maps.clone(),
                authored_m: metres_per_repeat.0,
            });
        }
    }
    let [Some(primary), Some(secondary)] = lanes else {
        return Err("construction_lane is incomplete; declare one Maps visual for Primary and one for Secondary".to_owned());
    };
    Ok([primary, secondary])
}
fn palette() -> &'static [SurfacePack; 2] {
    static PALETTE: std::sync::LazyLock<[SurfacePack; 2]> = std::sync::LazyLock::new(|| {
        let path = crate::assets::asset_root().join("materials/visuals.ron");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|err| {
            panic!(
                "{}: {err}; restore the required visual library",
                path.display()
            )
        });
        palette_of(&text).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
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
        "materials/visuals.ron visual {key:?} has no construction_lane; declare its palette lane"
    ))
}
pub(crate) fn lane_for_substance(name: &str) -> SurfaceLane {
    let registry = crate::substances::SubstanceRegistry::shipped_static();
    let key = registry.visual(name).unwrap_or_else(|| panic!("materials/materials.ron substance {name:?} has no visual; author a hard substance with its visual"));
    lane_for_visual(key).unwrap_or_else(|err| {
        panic!("materials/materials.ron substance {name:?} field visual: {err}")
    })
}

#[derive(ShaderType, Reflect, Debug, Clone, Default)]
pub(crate) struct SurfaceParams {
    /// `x`: the secondary pack's repeats per metre. `yzw`: unused.
    pub secondary: Vec4,
    /// The primary lane's visual's break records, then the secondary's
    /// ([`crate::construction::view::break_params`]).
    pub breaks: [Vec4; 6],
}

/// The secondary half of [`ConstructionMaterial`]: the secondary palette lane pack's three maps and their scale. Bindings
/// start at 100, bevy's convention for a material extension, clear of the `StandardMaterial` slots.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Surface {
    #[uniform(100)]
    pub params: SurfaceParams,
    #[texture(101)]
    #[sampler(102)]
    pub secondary_albedo: Handle<Image>,
    /// NO SAMPLER OF ITS OWN, and neither has the ARM: both read through the albedo's, which
    /// addresses and filters as theirs would. Every sampler a material declares counts against the
    /// 16 a stage gets on Metal and DX12 resource-binding tier 1.
    #[texture(103)]
    pub secondary_normal: Handle<Image>,
    #[texture(104)]
    pub secondary_arm: Handle<Image>,
    /// The construction's hole table ([`crate::construction::view::hole_table`]), or [`no_holes`] on the
    /// shared material, whose opaque variant never reads it.
    #[storage(105, read_only)]
    pub holes: Handle<ShaderBuffer>,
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
        _descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        _key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        assert!(
            layout.0.contains(Mesh::ATTRIBUTE_UV_1),
            "every construction mesh carries its authored palette lane and hole tag in UV1"
        );
        Ok(())
    }
}

/// The table the shared material binds: one empty record, as a storage binding holds at least one.
pub(crate) fn no_holes() -> ShaderBuffer {
    ShaderBuffer::from(vec![Vec4::ZERO])
}

/// `shared` for one construction with holes, its `table` bound (module doc). Alpha-masked at a cutoff
/// of 0, which no alpha falls below: the mask only makes bevy build the variant that may discard,
/// in the main pass and in the shadow pass.
pub(crate) fn holed(
    shared: &ConstructionMaterial,
    table: Handle<ShaderBuffer>,
) -> ConstructionMaterial {
    let mut holed = shared.clone();
    holed.base.alpha_mode = AlphaMode::Mask(0.0);
    holed.extension.holes = table;
    holed
}

/// The material every construction shares: both packs' maps through the surface sampler (repeat,
/// trilinear, anisotropic), the primary scale on the standard half's `uv_transform`, the secondary's on
/// the extension's, under the world's terrain shadow.
pub(crate) fn material(
    server: &AssetServer,
    loads: &mut PresentationLoads,
    materials: &mut Assets<ConstructionMaterial>,
    buffers: &mut Assets<ShaderBuffer>,
    terrain_shadow: &TerrainShadow,
) -> Handle<ConstructionMaterial> {
    let mut load = |pack: &SurfacePack, map: &str, encoding: MapEncoding| {
        required_map(server, loads, &pack.path(map), encoding, MapTiling::Repeat)
    };
    let [primary, secondary] = palette();
    let primary_albedo = load(primary, "diff", MapEncoding::Srgb);
    let primary_normal = load(primary, "nor_gl", MapEncoding::Linear);
    let primary_arm = load(primary, "arm", MapEncoding::Linear);
    let secondary_albedo = load(secondary, "diff", MapEncoding::Srgb);
    let secondary_normal = load(secondary, "nor_gl", MapEncoding::Linear);
    let secondary_arm = load(secondary, "arm", MapEncoding::Linear);
    materials.add(ConstructionMaterial {
        base: StandardMaterial {
            base_color_texture: Some(primary_albedo),
            // `nor_gl` is the OpenGL convention bevy reads (+Y green toward the image's top), so
            // no flip; `unit_box`'s tangents are built to the same convention.
            normal_map_texture: Some(primary_normal),
            // glTF ORM packing, which Poly Haven's `arm` is: R ambient occlusion, G roughness,
            // B metallic, one image feeding both slots.
            occlusion_texture: Some(primary_arm.clone()),
            metallic_roughness_texture: Some(primary_arm),
            // DERIVED identity factors: the declared pack's ARM channels supply both values.
            perceptual_roughness: 1.0,
            metallic: 1.0,
            uv_transform: Affine2::from_scale(Vec2::splat(primary.uv_per_m())),
            ..default()
        },
        extension: Surface {
            params: SurfaceParams {
                secondary: Vec4::new(secondary.uv_per_m(), 0.0, 0.0, 0.0),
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
            terrain_shadow_field: terrain_shadow.field.clone(),
            terrain_shadow: terrain_shadow.uniform,
        },
    })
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
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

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
    /// when it builds the view mesh, and the dedicated server never reads visuals.ron, so the
    /// shipped data is gated here: a material whose visual has no construction_lane would load on the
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
                "{key:?}: Maps(maps: {key:?}, metres_per_repeat: (1.0, Fixture(\"ASSUMED fixture\")), construction_lane: Some({lane}), takes_paint: false),"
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
            assert!(error.contains("construction_lane"), "{error}");
        }
    }

    /// THE SHIPPED MAPS ARE WHAT THE MATERIAL BINDS. Each of the six is a real KTX2 (not a Git LFS
    /// pointer) that bevy's own loader transcodes, 1024² with a full mip chain: a map that fails to
    /// load leaves every construction undrawn while its collider stands, and one without mips shimmers
    /// at every range a tank sees a house from. Pinned against `CompressedImageFormats::BC`, as the
    /// terrain's maps are: the transcode target follows the caller's flags, not the test machine.
    #[test]
    fn the_shipped_construction_maps_are_mipmapped_1k_ktx2() {
        use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
        // 1024² ⇒ 11 levels down to 1×1.
        const FULL_MIP_CHAIN: u32 = 11;
        for pack in palette() {
            for (map, is_srgb) in [("diff", true), ("nor_gl", false), ("arm", false)] {
                let path = pack.path(map);
                let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("assets")
                    .join(&path);
                let bytes = std::fs::read(&full).unwrap_or_else(|err| {
                    panic!("construction map missing at {}: {err}", full.display())
                });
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
    }

    /// The share of the kite `corners` (foot, right, tip, left; v down) at or above half coverage on
    /// one level of `side` × `side` texels, read between them, repeating, as the sampler reads.
    fn share_kept(coverage: &[u8], side: usize, corners: &[Vec2]) -> f32 {
        // Resolution: a prime, so that the points fall on every part of a texel alike.
        const POINTS: usize = 701;
        let texel = |x: usize, y: usize| f32::from(coverage[(y % side) * side + x % side]) / 255.0;
        let (mut inside, mut kept) = (0_u32, 0_u32);
        for v in 0..POINTS {
            for u in 0..POINTS {
                let point = (Vec2::new(u as f32, v as f32) + 0.5) / POINTS as f32;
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
                kept += u32::from(read.x + (read.y - read.x) * part.y >= 0.5);
            }
        }
        kept as f32 / inside as f32
    }

    /// WHAT A BARE CROWN HIDES DOES NOT DEPEND ON DISTANCE. The shipped twig picture is one linear
    /// channel with a full mip chain, and each spray's kite keeps, at every level of 8 texels a side
    /// or more, the share it keeps at level 0. Plainly averaged levels keep a fifth of it at 64 texels
    /// and nothing from 16 down, so a far crown would turn to glass; one factor for the whole picture
    /// keeps a fifth of a rod's at 8 (MEASURED, both). The levels of 4, 2 and 1 texels are outside the
    /// claim: there some spray has no texel of its own to hold its share in.
    ///
    /// A kite stays inside the picture because the sampler repeats: past the top edge its tip would
    /// find the stem's foot at the bottom one.
    #[test]
    fn each_spray_of_the_twig_picture_keeps_its_share_at_every_level() {
        use bevy::image::{CompressedImageFormats, ktx2_buffer_to_image};
        use bevy::render::render_resource::TextureFormat;
        const SMALLEST: usize = 8;
        // Resolution: twice what `share_kept`'s points leave open (MEASURED, 0.9 % at most).
        const TOLERANCE: f32 = 0.02;
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/constructions/twigs");
        let bytes = std::fs::read(folder.join("twigs.ktx2")).expect("the twig picture is shipped");
        assert!(
            bytes.len() > 4096,
            "twigs.ktx2 is {} bytes — a Git LFS POINTER, not the picture",
            bytes.len(),
        );
        let image = ktx2_buffer_to_image(&bytes, CompressedImageFormats::NONE, false)
            .expect("the twig picture loads");
        let descriptor = &image.texture_descriptor;
        assert_eq!(descriptor.format, TextureFormat::R8Unorm);
        assert_eq!(descriptor.size.width, descriptor.size.height);
        assert_eq!(
            descriptor.mip_level_count,
            descriptor.size.width.ilog2() + 1,
            "the twig picture carries a full mip chain",
        );

        let kites =
            std::fs::read_to_string(folder.join("twigs.ron")).expect("its kites are shipped");
        let kites: std::collections::BTreeMap<String, Vec<Vec2>> =
            ron::from_str(&kites).expect("readable kites");
        assert!(!kites.is_empty(), "the twig picture holds a spray");
        for (spray, corners) in &kites {
            assert!(
                corners
                    .iter()
                    .all(|corner| corner.cmpge(Vec2::ZERO).all() && corner.cmple(Vec2::ONE).all()),
                "{spray}'s kite leaves the picture: {corners:?}",
            );
            let mut levels = image
                .data
                .as_deref()
                .expect("a loaded picture holds its texels");
            let mut side = descriptor.size.width as usize;
            let whole = share_kept(levels, side, corners);
            while side >= SMALLEST {
                let share = share_kept(levels, side, corners);
                assert!(
                    (share / whole - 1.0).abs() <= TOLERANCE,
                    "{spray} keeps {share:.4} of its kite on the level of {side} texels and \
                     {whole:.4} on level 0; remake the picture with scripts/visuals/twig_sprays.py",
                );
                levels = &levels[side * side..];
                side /= 2;
            }
        }
    }
}
