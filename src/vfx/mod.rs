//! The game's damage-model VFX, game state only.
//!
//! Invariant (ADR-0014): these systems subscribe to simulation seams but write no simulation state;
//! randomness is view-local. Windowed client compositions mount this module, not the server.

use bevy::prelude::*;

pub(crate) mod billboard;
mod blast;
pub(crate) use blast::ThrownOut;
#[cfg(all(test, feature = "audio"))]
pub(crate) use blast::tests::thrown_up;
#[cfg(feature = "audio")]
pub(crate) use blast::{Lump, Scattered, middle as middle_of_burst};
mod ember;
mod ground;
mod impact;
pub(crate) mod look;
pub(crate) use look::{
    ConstructionCracks, construction_coat, construction_cracks, construction_holes,
    construction_joinery, construction_mends, construction_pressed, construction_twigs,
    construction_wood, diagram, wires,
};
pub(crate) mod noise;
mod rubble_dust;
pub(crate) use rubble_dust::RubbleDust;
mod tracer;
mod trail;

#[cfg(test)]
pub(crate) use trail::{TrailHarnessSet, TrailStationMeshEvidence, VfxTrailMaterial};

/// A fresh battlefield has no ground scars or other billboards from its predecessor. Ring slots
/// and shared materials survive; their occupants do not. Expired occupants can already be gone.
pub(crate) fn reconstruct_world(world: &mut World) {
    let mut occupants = Vec::new();
    // Dedicated worlds have no view pipeline or billboard ring.
    if let Some(mut ring) = world.get_resource_mut::<billboard::BillboardRing>() {
        occupants.extend(std::mem::take(&mut *ring).live);
    }
    if let Some(mut ring) = world.get_resource_mut::<impact::GroundMarkRing>() {
        occupants.extend(std::mem::take(&mut *ring).0.live);
    }
    if let Some(mut ring) = world.get_resource_mut::<rubble_dust::RubbleDustRing>() {
        occupants.extend(std::mem::take(&mut *ring).puffs.live);
    }
    if let Some(mut blasts) = world.get_resource_mut::<blast::Blasts>() {
        blasts.clear();
    }
    for entity in occupants {
        // A ring keeps an occupant's id past its own end-of-life despawn; that one is already gone.
        let _ = world.try_despawn(entity);
    }
}

/// Light the effects as the world's sky does: their palettes hold its colour. A billboard in the air keeps
/// the light it rose in; a blast ends with its light.
pub(crate) fn relight(world: &mut World) {
    let palettes = ground::DustPalettes::from_world(world);
    world.insert_resource(palettes);
    let blasts = blast::Blasts::from_world(world);
    world.insert_resource(blasts);
    world
        .resource_mut::<billboard::BillboardFamilies>()
        .retire();
    const MOUNTED: &str = "what these set up at the start stands in every world that draws";
    world
        .run_system_cached(impact::setup_impact_assets)
        .expect(MOUNTED);
    world
        .run_system_cached(trail::setup_trail_assets)
        .expect(MOUNTED);
}

/// How bright, in lux, each holder of the sky's light takes it to be.
#[cfg(test)]
pub(crate) fn lit_at(world: &World) -> [f32; 2] {
    [
        world.resource::<impact::ImpactAssets>().light,
        world.resource::<ground::DustPalettes>().light,
    ]
    .map(|light| light.lux)
}

/// How bright, in lux, the blasts take the sun to be.
#[cfg(test)]
pub(crate) fn sunned_at(world: &World) -> f32 {
    world.resource::<blast::Blasts>().sun_lux()
}

#[cfg(test)]
mod world_cycle_tests {
    use super::*;

    /// Ground scars, rubble dust and blasts have eviction rings of their own; a world change must
    /// retire those too, even when the ordinary effects' occupants have already expired. The next map's
    /// players rely on no ring retaining a mark from the previous construction.
    #[test]
    fn a_fresh_world_retires_ground_scars_and_other_billboards() {
        let mut world = World::new();
        world.init_resource::<billboard::BillboardRing>();
        world.init_resource::<impact::GroundMarkRing>();
        world.init_resource::<rubble_dust::RubbleDustRing>();
        world.insert_resource(blast::Blasts::with_one());
        let live = world.spawn_empty().id();
        let scar = world.spawn_empty().id();
        let puff = world.spawn_empty().id();
        let expired = world.spawn_empty().id();
        world.despawn(expired);
        world
            .resource_mut::<billboard::BillboardRing>()
            .live
            .extend([expired, live]);
        world
            .resource_mut::<impact::GroundMarkRing>()
            .0
            .live
            .push_back(scar);
        world
            .resource_mut::<rubble_dust::RubbleDustRing>()
            .puffs
            .live
            .push_back(puff);
        reconstruct_world(&mut world);
        for retired in [live, scar, puff] {
            assert!(world.get_entity(retired).is_err());
        }
        assert!(world.resource::<billboard::BillboardRing>().live.is_empty());
        assert!(world.resource::<impact::GroundMarkRing>().0.live.is_empty());
        assert!((world.resource::<rubble_dust::RubbleDustRing>().puffs.live).is_empty());
        assert_eq!(world.resource::<blast::Blasts>().count(), 0);
    }
}

#[cfg(test)]
pub(crate) fn mount_trail_loss_harness(app: &mut App) {
    trail::mount_loss_harness(app);
}

pub fn plugin(app: &mut App) {
    look::load();
    app.init_resource::<ViewRng>();
    app.add_plugins((
        billboard::plugin,
        impact::plugin,
        blast::plugin,
        trail::plugin,
        ember::plugin,
        tracer::plugin,
        rubble_dust::plugin,
    ));
    app.init_resource::<crate::assets::PresentationLoads>()
        .add_systems(PreStartup, require_textures);
}

/// The texture catalog shared by the load gate and the effect setups. Procedural noise and LUTs
/// have no file dependency. Each path is stated once, here.
#[derive(Clone, Copy)]
pub(super) enum Texture {
    Glow,
    ImpactDust,
    Spark,
}

impl Texture {
    const ALL: [Self; 3] = [Self::Glow, Self::ImpactDust, Self::Spark];

    const fn path(self) -> &'static str {
        match self {
            Self::Glow => "vfx/glow.png",
            Self::ImpactDust => "vfx/impact_dust.png",
            Self::Spark => "vfx/spark_atlas.png",
        }
    }
}

/// Check each file is there, and make the warm-up and the first tank wait for it to load.
fn require_textures(
    asset_server: Res<AssetServer>,
    mut required: ResMut<crate::assets::PresentationLoads>,
) {
    let root = crate::assets::asset_root();
    for texture in Texture::ALL {
        crate::assets::require_file(&root, texture.path(), "vfx::Texture");
        let handle: Handle<Image> = asset_server.load(texture.path());
        required
            .0
            .push((texture.path().to_owned(), handle.untyped()));
    }
}

/// The splitmix64 finalizer's two multiply-xorshift rounds — the bit-mixing core shared by
/// [`ViewRng::next_f32`] and the lattices of value noise ([`noise`], [`trail::noise_texture`]). It is
/// deliberately *just* the two rounds: `ViewRng` follows it with a final `z ^= z >> 31`, the lattices do
/// not, so folding that step in here would change one output or the other. Cosmetic, view-side only (never
/// the sim's determinism domain).
pub(super) fn mix64(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB)
}

/// View-layer RNG for cosmetic variation (sprite roll, scale jitter, flipbook start frames). A tiny
/// splitmix64 — deliberately NOT the sim's determinism domain: it is seeded from wall-clock entropy,
/// lives only in the windowed clients, and nothing the sim hashes or replicates ever reads it.
/// Tests construct it with a fixed seed for reproducibility.
#[derive(Resource)]
pub(crate) struct ViewRng(u64);

impl Default for ViewRng {
    fn default() -> Self {
        // Wall-clock nanos are plenty for cosmetic variation; view-side only (see the type doc).
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self::seeded(seed)
    }
}

impl ViewRng {
    pub(crate) fn seeded(seed: u64) -> Self {
        Self(seed)
    }

    /// Next uniform sample in `[0, 1)` (splitmix64, top 24 bits).
    pub(crate) fn next_f32(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = mix64(self.0);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Next uniform sample in `[lo, hi)`.
    pub(crate) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

#[cfg(test)]
pub(crate) mod gpu_layout_tests {
    use bevy::reflect::{TypeInfo, Typed};
    use bevy::render::render_resource::ShaderType;
    use bevy::render::render_resource::encase::{self, internal::WriteInto};
    use wgpu::naga;

    use super::{billboard::VfxParams, trail::TrailParams};

    /// Effect setup and admission share the catalog; every declared texture must be exported and
    /// hydrated before a client can play.
    #[test]
    fn vfx_dependencies_resolve_before_play() {
        let root = crate::assets::asset_root();
        for texture in super::Texture::ALL {
            crate::assets::require_file(&root, texture.path(), "vfx::Texture");
        }
    }

    const LANE_WGSL: &str = "vec4<f32>";

    /// The `(name, type)` of every field of a reflected struct, in declaration order, each type as WGSL
    /// writes it: what [`wgsl_lanes`] reads of the shader's half.
    pub(crate) fn typed_lanes<T: Typed>() -> Vec<(String, String)> {
        let lanes = (T::type_info().as_struct()).expect("a uniform is a struct with named fields");
        (lanes.iter())
            .map(|lane| {
                let rust = lane
                    .type_info()
                    .expect("a uniform's field is no dynamic type");
                (lane.name().to_owned(), wgsl_type(rust))
            })
            .collect()
    }

    fn wgsl_type(rust: &TypeInfo) -> String {
        if let TypeInfo::Array(array) = rust {
            let item = array
                .item_info()
                .expect("a uniform's array holds no dynamic type");
            return format!("array<{}, {}>", wgsl_type(item), array.capacity());
        }
        match rust.type_path() {
            number @ ("f32" | "u32") => number,
            "glam::Vec2" => "vec2<f32>",
            "glam::Vec3" => "vec3<f32>",
            "glam::Vec4" => LANE_WGSL,
            "glam::UVec3" => "vec3<u32>",
            "glam::Mat3" => "mat3x3<f32>",
            // A block of a block has one name on both sides. Any other type's name is none of WGSL's, so the
            // two sides then differ, and the type wants an arm here.
            _ => rust.type_path_table().short_path(),
        }
        .to_owned()
    }

    /// The `(name, type)` of every field of `struct <name>` in a WGSL source, in declaration order, an array's
    /// length as the number it is.
    pub(crate) fn wgsl_lanes(source: &str, name: &str) -> Vec<(String, String)> {
        let block = source
            .split_once(&format!("struct {name} {{"))
            .and_then(|(_, rest)| rest.split_once('}'))
            .unwrap_or_else(|| panic!("no `struct {name}` block in the shader"))
            .0;
        block
            .lines()
            .map(|line| line.split("//").next().unwrap_or_default().trim())
            .filter(|line| !line.is_empty())
            .map(|line| {
                let (field, ty) = line
                    .trim_end_matches(',')
                    .split_once(':')
                    .unwrap_or_else(|| panic!("`{line}` is not a `field: type` declaration"));
                (field.trim().to_owned(), counted(source, ty.trim()))
            })
            .collect()
    }

    /// `ty`, and where it is an array as long as a constant of `source`, that constant's value for its name.
    fn counted(source: &str, ty: &str) -> String {
        let array = ty.strip_suffix('>').and_then(|ty| ty.rsplit_once(", "));
        let length = array.and_then(|(_, name)| {
            let (_, value) = source.split_once(&format!("const {name}: u32 = "))?;
            value.split_once("u;")
        });
        match (array, length) {
            (Some((item, _)), Some((length, _))) => format!("{item}, {length}>"),
            _ => ty.to_owned(),
        }
    }

    pub(crate) fn shader(file: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/shaders")
            .join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
    }

    /// The laws of a tank's surface as one module, with the contact shade's table which they read.
    pub(crate) fn surface_laws() -> naga::Module {
        let contact = shader("contact.wesl");
        let at = contact.find("struct Shown {").expect("the table's structs");
        let (table, _) = contact[at..]
            .split_once("fn under_sky")
            .expect("the light's half");
        let laws = [
            "surface_noise.wesl",
            "tank_dirt.wesl",
            "tank_edges.wesl",
            "tank_grain.wesl",
            "tank_hits.wesl",
            "tank_places.wesl",
            "tank_polish.wesl",
            "tank_stripped.wesl",
            "tank_wear.wesl",
            "tank_weather.wesl",
        ];
        let source: String = std::iter::once(table.to_owned())
            .chain(laws.map(shader))
            .collect::<String>()
            .lines()
            .filter(|line| !line.starts_with("import "))
            .flat_map(|line| [line, "\n"])
            .collect();
        let source = source.replace("@group(MATERIAL_BIND_GROUP)", "@group(0)");
        naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)))
    }

    /// `module` reads in the bytes of `laid`, by its struct `name`, what `laid` says: both are put in the
    /// words of a derived `Debug`, the same text where names, types and places agree.
    pub(crate) fn assert_read_as_laid<T: ShaderType + WriteInto + std::fmt::Debug>(
        module: &naga::Module,
        name: &str,
        laid: &T,
    ) {
        let mut bytes = encase::StorageBuffer::new(Vec::<u8>::new());
        bytes.write(laid).expect("a vector grows");
        let (read, laid) = (
            as_the_shader_reads(module, name, &bytes.into_inner()),
            format!("{laid:?}"),
        );
        for (read, laid) in read.split(", ").zip(laid.split(", ")) {
            assert_eq!(read, laid);
        }
        assert_eq!(read.len(), laid.len());
    }

    fn as_the_shader_reads(module: &naga::Module, name: &str, bytes: &[u8]) -> String {
        let (_, laid) = (module.types.iter())
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .unwrap_or_else(|| panic!("no `struct {name}` in the shader"));
        let naga::TypeInner::Struct { span, .. } = laid.inner else {
            panic!("`{name}` is a struct");
        };
        assert_eq!(
            bytes.len(),
            span as usize,
            "`{name}` is as long as it is laid"
        );
        read(module, laid, bytes)
    }

    fn read(module: &naga::Module, ty: &naga::Type, bytes: &[u8]) -> String {
        let scalar = |kind, at: usize| {
            let word = bytes[at..at + 4].try_into().expect("four bytes");
            match kind {
                naga::ScalarKind::Float => format!("{:?}", f32::from_le_bytes(word)),
                naga::ScalarKind::Uint => format!("{:?}", u32::from_le_bytes(word)),
                other => panic!("no table holds a {other:?}"),
            }
        };
        let vector = |size: naga::VectorSize, kind: naga::ScalarKind, at: usize| {
            let unsigned = if kind == naga::ScalarKind::Uint {
                "U"
            } else {
                ""
            };
            let lanes: Vec<_> = (0..size as usize)
                .map(|nth| scalar(kind, at + 4 * nth))
                .collect();
            format!("{unsigned}Vec{}({})", lanes.len(), lanes.join(", "))
        };
        let of = |ty: naga::Handle<naga::Type>, at: u32| {
            read(module, &module.types[ty], &bytes[at as usize..])
        };
        match &ty.inner {
            naga::TypeInner::Scalar(is) => scalar(is.kind, 0),
            naga::TypeInner::Vector { size, scalar: is } => vector(*size, is.kind, 0),
            // The lanes of three rows and of four are laid alike.
            naga::TypeInner::Matrix {
                columns,
                rows,
                scalar: is,
            } => {
                let columns: Vec<_> = (0..*columns as usize)
                    .map(|nth| vector(*rows, is.kind, 16 * nth))
                    .collect();
                format!("[{}]", columns.join(", "))
            }
            naga::TypeInner::Array {
                base,
                size: naga::ArraySize::Constant(count),
                stride,
            } => {
                let all: Vec<_> = (0..count.get())
                    .map(|nth| of(*base, nth * stride))
                    .collect();
                format!("[{}]", all.join(", "))
            }
            naga::TypeInner::Struct { members, .. } => {
                let fields: Vec<_> = (members.iter())
                    .map(|field| {
                        let name = field.name.as_deref().expect("WGSL names every field");
                        format!("{name}: {}", of(field.ty, field.offset))
                    })
                    .collect();
                let name = ty.name.as_deref().expect("WGSL names every struct");
                format!("{name} {{ {} }}", fields.join(", "))
            }
            other => panic!("no table holds a {other:?}"),
        }
    }

    /// The uniform-layout LAW: each vfx uniform's WGSL block and its Rust struct declare the same
    /// lanes, in the same order, all of them `vec4`, which the billboards' table takes its stride from.
    /// The two halves are uploaded through Encase against a WGSL block nothing else validates, so a field
    /// added, dropped or reordered on one side alone silently reinterprets every lane after it.
    #[test]
    fn project_vfx_uniforms_agree_with_their_shaders() {
        for (written, file, name) in [
            (
                typed_lanes::<VfxParams>(),
                "vfx_billboard.wesl",
                "VfxParams",
            ),
            (
                typed_lanes::<TrailParams>(),
                "vfx_trail.wesl",
                "TrailParams",
            ),
        ] {
            assert_eq!(written, wgsl_lanes(&shader(file), name), "{file}");
            for (lane, ty) in written {
                assert_eq!(ty, LANE_WGSL, "{file}: lane `{lane}`");
            }
        }
    }
}
