//! The game's damage-model VFX, game state only.
//!
//! Invariant (ADR-0014): these systems subscribe to simulation seams but write no simulation state;
//! randomness is view-local. Windowed client compositions mount this module, not the server.

use bevy::prelude::*;

pub(crate) mod billboard;
mod ember;
mod ground;
/// The decals that draw each vehicle's replicated hull marks.
mod hull_marks;
pub(crate) use hull_marks::MarkMaterial;
mod impact;
pub(crate) mod look;
pub(crate) use look::{
    ConstructionCracks, construction_cracks, construction_twigs, construction_wood, diagram,
};
mod muzzle;
pub(crate) mod noise;
mod rubble_dust;
pub(crate) use rubble_dust::RubbleDust;
mod scatter_hit;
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
    for entity in occupants {
        // A ring keeps an occupant's id past its own end-of-life despawn; that one is already gone.
        let _ = world.try_despawn(entity);
    }
}

/// Light the effects as the world's sky does: their palettes hold its colour. What is in the air keeps the
/// light it rose in.
pub(crate) fn relight(world: &mut World) {
    let palettes = muzzle::DustPalettes::from_world(world);
    world.insert_resource(palettes);
    world
        .resource_mut::<billboard::BillboardFamilies>()
        .retire();
    const MOUNTED: &str = "what these set up at the start stands in every world that draws";
    world
        .run_system_cached(impact::setup_impact_assets)
        .expect(MOUNTED);
    world
        .run_system_cached(muzzle::setup_muzzle_assets)
        .expect(MOUNTED);
    world
        .run_system_cached(trail::setup_trail_assets)
        .expect(MOUNTED);
}

/// How bright, in lux, each holder of the sky's light takes it to be.
#[cfg(test)]
pub(crate) fn lit_at(world: &World) -> [f32; 3] {
    [
        world.resource::<impact::ImpactAssets>().light,
        world.resource::<muzzle::MuzzleVfxAssets>().light,
        world.resource::<muzzle::DustPalettes>().light,
    ]
    .map(|light| light.lux)
}

#[cfg(test)]
mod world_cycle_tests {
    use super::*;

    /// Ground scars and rubble dust have eviction rings of their own; a world change must retire
    /// those too, even when the ordinary effects' occupants have already expired. The next map's
    /// players rely on no ring retaining a mark from the previous construction.
    #[test]
    fn a_fresh_world_retires_ground_scars_and_other_billboards() {
        let mut world = World::new();
        world.init_resource::<billboard::BillboardRing>();
        world.init_resource::<impact::GroundMarkRing>();
        world.init_resource::<rubble_dust::RubbleDustRing>();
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
        muzzle::plugin,
        trail::plugin,
        ember::plugin,
        tracer::plugin,
        // The scatter-crossing read: rides `impact`'s terrain effects, so it mounts after it.
        scatter_hit::plugin,
        hull_marks::plugin,
        rubble_dust::plugin,
    ));
    app.init_resource::<crate::assets::PresentationLoads>()
        .add_systems(PreStartup, require_textures);
}

/// The texture catalog shared by the load gate and the effect setups. Procedural noise and LUTs
/// have no file dependency. Each path is stated once, here.
#[derive(Clone, Copy)]
pub(super) enum Texture {
    FlashCore,
    BlastCoreA,
    BlastCoreB,
    MgCore,
    FlashFlames,
    Smoke,
    ImpactDust,
    Spark,
}

impl Texture {
    const ALL: [Self; 8] = [
        Self::FlashCore,
        Self::BlastCoreA,
        Self::BlastCoreB,
        Self::MgCore,
        Self::FlashFlames,
        Self::Smoke,
        Self::ImpactDust,
        Self::Spark,
    ];

    const fn path(self) -> &'static str {
        match self {
            Self::FlashCore => "vfx/flash_core_atlas.png",
            Self::BlastCoreA => "vfx/blast_core_a.ktx2",
            Self::BlastCoreB => "vfx/blast_core_b.ktx2",
            Self::MgCore => "vfx/mg_core.png",
            Self::FlashFlames => "vfx/flash_flames_atlas.png",
            Self::Smoke => "vfx/smoke_atlas.png",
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
    use std::mem::size_of;

    use bevy::math::Vec4;
    use bevy::reflect::{TypeInfo, Typed};
    use bevy::render::render_resource::ShaderType;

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

    /// A `Vec4` lane, both sides of the wire.
    const LANE_BYTES: usize = 16;
    const LANE_WGSL: &str = "vec4<f32>";

    /// The field names of a derived-`Debug` struct, in DECLARATION order. Neither uniform type is
    /// `Reflect`, and `Debug` is generated from the same field list the uniform is packed from, so
    /// it is the field order — reordering, adding or removing one moves this list.
    pub(crate) fn rust_lanes<T: std::fmt::Debug>(value: &T) -> Vec<String> {
        let text = format!("{value:?}");
        let body = text
            .split_once('{')
            .and_then(|(_, rest)| rest.rsplit_once('}'))
            .expect("a derived struct Debug")
            .0;
        let mut lanes = Vec::new();
        let mut token = String::new();
        let mut depth = 0usize;
        for ch in body.chars() {
            match ch {
                '(' | '[' | '{' => {
                    depth += 1;
                    token.clear();
                }
                ')' | ']' | '}' => {
                    depth = depth.saturating_sub(1);
                    token.clear();
                }
                ':' if depth == 0 => lanes.push(std::mem::take(&mut token).trim().to_owned()),
                ',' if depth == 0 => token.clear(),
                _ => token.push(ch),
            }
        }
        lanes
    }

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
            "glam::Vec3" => "vec3<f32>",
            "glam::Vec4" => LANE_WGSL,
            other => panic!("say here how WGSL writes `{other}`"),
        }
        .to_owned()
    }

    /// The `(name, type)` of every field of `struct <name>` in a WGSL source, in declaration order.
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
                (field.trim().to_owned(), ty.trim().to_owned())
            })
            .collect()
    }

    pub(crate) fn shader(file: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/shaders")
            .join(file);
        std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{}: {err}", path.display()))
    }

    /// The uniform-layout LAW: each vfx uniform's WGSL block and its Rust struct declare the same
    /// lanes, in the same order, all of them `vec4`, and the Rust size is that lane count. The two
    /// halves are uploaded through Encase against a WGSL block nothing else validates, so a field
    /// added, dropped or reordered on one side alone silently reinterprets every lane after it.
    #[test]
    fn project_vfx_uniforms_agree_with_their_shaders() {
        // Written as LITERALS, so a lane added to either struct is a compile error here before it
        // is a mismatch below.
        let billboard = VfxParams {
            frame: Vec4::ZERO,
            fade: Vec4::ZERO,
            glow: Vec4::ZERO,
        };
        let trail = TrailParams {
            shape: Vec4::ZERO,
            glow: Vec4::ZERO,
        };
        for (rust, wgsl, file, size) in [
            (
                rust_lanes(&billboard),
                wgsl_lanes(&shader("vfx_billboard.wesl"), "VfxParams"),
                "vfx_billboard.wesl",
                (size_of::<VfxParams>(), VfxParams::min_size().get() as usize),
            ),
            (
                rust_lanes(&trail),
                wgsl_lanes(&shader("vfx_trail.wesl"), "TrailParams"),
                "vfx_trail.wesl",
                (
                    size_of::<TrailParams>(),
                    TrailParams::min_size().get() as usize,
                ),
            ),
        ] {
            let names: Vec<String> = wgsl.iter().map(|(name, _)| name.clone()).collect();
            assert_eq!(rust, names, "{file}: lane names/order must match Rust");
            for (name, ty) in &wgsl {
                assert_eq!(ty, LANE_WGSL, "{file}: lane `{name}` must stay a vec4");
            }
            assert_eq!(
                size,
                (rust.len() * LANE_BYTES, rust.len() * LANE_BYTES),
                "{file}: the Rust struct must be exactly its {} lanes",
                rust.len()
            );
        }
    }
}
