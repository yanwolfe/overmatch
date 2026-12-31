//! Draws [`Blasts`]. The clouds and the shade they throw are looked through into a picture smaller than
//! the view, once the solid scene stands (`scene_depth`). That picture is laid over the scene as one item
//! among the see-through things, at the nearest blast's distance: the clods and jets before it, what glows
//! after.
//! A view that has no cloud before it pays for no picture.
//! The shaders are `assets/shaders/blast_cloud.wesl` and `blast_bits.wesl`.

use std::collections::HashMap;

use bevy::camera::MainPassResolutionOverride;
use bevy::camera::primitives::{Aabb, Frustum};
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::core_3d::{
    CORE_3D_DEPTH_FORMAT, Transparent3d, TransparentSortingInfo3d, main_transparent_pass_3d,
};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::ecs::query::ROQueryItem;
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::{Read, SRes};
use bevy::image::ToExtents;
use bevy::math::Affine3A;
use bevy::pbr::main_transmissive_pass_3d;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_resource::ExtractResourcePlugin;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_phase::{
    AddRenderCommand, DrawFunctions, PhaseItemExtraIndex, RenderCommand, RenderCommandResult,
    TrackedRenderPass, ViewSortedRenderPhases,
};
use bevy::render::render_resource::binding_types::{
    sampler, storage_buffer_read_only, texture_2d, texture_3d, texture_depth_2d,
    texture_depth_2d_multisampled, uniform_buffer,
};
use bevy::render::render_resource::encase::internal::WriteInto;
use bevy::render::render_resource::{
    AddressMode, BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
    BlendState, CachedRenderPipelineId, ColorTargetState, ColorWrites, CompareFunction,
    DepthBiasState, DepthStencilState, DynamicUniformBuffer, Face, FilterMode, FragmentState,
    LoadOp, MipmapFilterMode, MultisampleState, Operations, PipelineCache, PrimitiveState,
    PrimitiveTopology, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
    ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, StencilState, StorageBuffer,
    StoreOp, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
    TextureView, UniformBuffer, VertexState,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::texture::{GpuImage, TextureCache};
use bevy::render::view::{ExtractedView, Msaa, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{
    Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
};
use bevy::shader::{Shader, ShaderDefVal};

use super::film::{Film, Pictures, Pour};
use super::look::look;
use super::{Bit, Blast, Blasts, Clock, Filmed, Kind, gravity_mps2, light, ramp};
use crate::assets::PresentationLoads;
use crate::render_policy::sees_battlefield;
use crate::render_scale::ready_pipeline;
use crate::scene_depth::{MainPassDepth, copy_main_pass_depth};
use crate::settings::{Settings, SmokeDetail};

/// The clouds' light, already multiplied by their cover, and the cover.
const PICTURE_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Resolution: a ball's shade is drawn this many radii off its axis, where it takes less than a hundredth.
const SHADE_REACHES: f32 = 1.7;

/// Resolution: what a step gets wrong grows with how much smoke it crosses, so a cloud with less than this
/// to a voxel of its film is looked through in longer steps, up to so many times as long. MEASURED on the
/// design's page, High, gun smoke and late bursts: the mean error of lightness against a picture without
/// shortcuts is 2.7 of 100 with them and without, and a late cloud costs half the readings.
const LONGER_UNDER: f32 = 0.21;
const LONGEST_STEP: f32 = 3.0;

/// Resolution: what a level of [`SmokeDetail`] costs less than the best one.
struct Detail {
    /// How many pixels of the view one of the clouds' picture stands for, each way.
    shrink: u32,
    /// Which size of the film is looked through: 0, or half of that a side.
    level: u32,
    /// The least clod that is drawn, m.
    least_clod_m: f32,
}

impl From<SmokeDetail> for Detail {
    fn from(detail: SmokeDetail) -> Self {
        match detail {
            // MEASURED on the design's page: a third of the readings, and a cloud hides as much.
            SmokeDetail::Low => Self {
                shrink: 3,
                level: 1,
                least_clod_m: 0.01,
            },
            SmokeDetail::High => Self {
                shrink: 2,
                level: 0,
                least_clod_m: 0.0,
            },
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    let films = Pour::ALL.map(Film::shipped);
    for film in &films {
        film.verify(&crate::assets::asset_root());
    }
    app.init_resource::<PresentationLoads>()
        .add_systems(PreStartup, load)
        .add_plugins(ExtractResourcePlugin::<Pictures>::default());
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return; // A headless composition draws nothing.
    };
    render_app
        .insert_resource(Drawn::of(films))
        .allow_ambiguous_resource::<SpecializedRenderPipelines<Passes>>()
        .init_gpu_resource::<SpecializedRenderPipelines<Passes>>()
        .add_render_command::<Transparent3d, LayOver>()
        .add_systems(RenderStartup, init)
        .add_systems(ExtractSchedule, extract)
        .add_systems(
            Render,
            (
                queue.in_set(RenderSystems::Queue).ambiguous_with_all(),
                prepare
                    .in_set(RenderSystems::PrepareResources)
                    .ambiguous_with_all(),
                bind.in_set(RenderSystems::PrepareBindGroups)
                    .ambiguous_with_all(),
            ),
        )
        .add_systems(
            Core3d,
            look_through
                .after(copy_main_pass_depth)
                .before(main_transmissive_pass_3d)
                .before(main_transparent_pass_3d)
                .in_set(Core3dSystems::MainPass),
        );
}

fn load(mut commands: Commands, assets: Res<AssetServer>, mut required: ResMut<PresentationLoads>) {
    commands.insert_resource(Pictures::load(&assets, &mut required));
}

/// This frame's blasts.
#[derive(Resource)]
struct Drawn {
    /// Beside [`Pour::ALL`], as `shared`.
    films: [Film; Pour::ALL.len()],
    /// A film and the look every cloud shares, as the shader reads them.
    shared: [UniformBuffer<SharedLook>; Pour::ALL.len()],
    detail: Detail,
    /// Where each stands, for the order of the see-through things.
    places: Vec<Vec3>,
    /// What the clouds and the shade they throw fill, each a box and where it stands: for who sees any.
    filled: Vec<(Aabb, Affine3A)>,
    clouds: Sent<Cloud>,
    /// Beside each of `clouds`: the film it is shown from.
    pours: Vec<Pour>,
    shades: Sent<Shade>,
    bits: Sent<Thrown>,
    /// Beside each of `bits`: whose they are, the step that draws them, and how many are drawn.
    thrown: Vec<(u64, Step, u32)>,
    /// What each blast throws, sent to the card once.
    stored: HashMap<u64, StorageBuffer<Vec<Bit>>>,
}

/// Uniforms of one kind, and where each lies in their buffer.
struct Sent<T: ShaderType> {
    all: Vec<T>,
    buffer: DynamicUniformBuffer<T>,
    offsets: Vec<u32>,
}

impl<T: ShaderType> Default for Sent<T> {
    fn default() -> Self {
        Self {
            all: Vec::new(),
            buffer: DynamicUniformBuffer::default(),
            offsets: Vec::new(),
        }
    }
}

impl<T: ShaderType + WriteInto> Sent<T> {
    fn send(&mut self, device: &RenderDevice, queue: &RenderQueue) {
        self.buffer.clear();
        self.offsets.clear();
        self.offsets
            .extend(self.all.iter().map(|one| self.buffer.push(one)));
        self.buffer.write_buffer(device, queue);
    }
}

/// `Cloud` in `blast_cloud.wesl`, which says what each is.
#[derive(Debug, ShaderType)]
struct Cloud {
    world_from_box: Mat3,
    box_from_world: Mat3,
    at: Vec3,
    scale: f32,
    low: Vec3,
    frame: f32,
    high: Vec3,
    toward_next: f32,
    from_high: [Vec4; 3],
    from_low: [Vec4; 3],
    sun: Vec3,
    grown: f32,
    smoke: Vec3,
    next_grown: f32,
    soil: Vec3,
    thickest: f32,
    fire_cd_m2: f32,
    brightest: f32,
    left: f32,
    worn: f32,
    longer: f32,
}

/// `Film` in `blast_cloud.wesl`.
#[derive(Debug, ShaderType)]
struct SharedLook {
    voxels: Vec3,
    across: f32,
    size: Vec3,
    down: f32,
    foot: Vec3,
    burning_down: f32,
    blocks: Vec3,
    level: f32,
    burning: f32,
    light_power: f32,
    lump_m: Vec2,
    lump_depth: Vec2,
    worn_depth: f32,
    fire_cover: f32,
    lump_shade: Vec2,
    fire_lumps: Vec2,
    fire_shade: Vec2,
    soil_shows: Vec2,
    cool: Vec3,
    fine_rim: f32,
    warm: Vec3,
    fine_core: f32,
    hot: Vec3,
    fine_shade: f32,
    warm_at: Vec2,
    hot_at: Vec2,
    fine_repeats: Vec2,
    fine_relief: f32,
    fine_fire: f32,
    thin_more: f32,
    fine_damped: f32,
}

/// `Shade` in `blast_cloud.wesl`.
#[derive(Debug, ShaderType)]
struct Shade {
    at: Vec3,
    radius: f32,
    toward_sun: Vec3,
    takes: f32,
    reach: f32,
}

/// `Thrown` in `blast_bits.wesl`.
#[derive(Debug, ShaderType)]
struct Thrown {
    age_s: f32,
    shutter_s: f32,
    left: f32,
    gravity: f32,
    keeps: f32,
    soft: Vec2,
    ragged: f32,
    sun: Vec3,
    toward_sun: Vec3,
    sky_high: [Vec4; 3],
    sky_low: [Vec4; 3],
}

impl Drawn {
    fn of(films: [Film; Pour::ALL.len()]) -> Self {
        let detail = Detail::from(SmokeDetail::High);
        Self {
            shared: Pour::ALL
                .map(|pour| SharedLook::of(pour, &films[pour as usize], &detail).into()),
            films,
            detail,
            places: Vec::new(),
            filled: Vec::new(),
            clouds: Sent::default(),
            pours: Vec::new(),
            shades: Sent::default(),
            bits: Sent::default(),
            thrown: Vec::new(),
            stored: HashMap::new(),
        }
    }
}

impl Thrown {
    /// What nothing dims yet, `age_s` after it was thrown.
    fn of(age_s: f32) -> Self {
        let (light, look) = (light(), look());
        Self {
            age_s,
            shutter_s: look.bits.shutter_s,
            left: 0.0,
            gravity: gravity_mps2(),
            keeps: look.flash.splinter_keeps,
            soft: look.bits.soft.into(),
            ragged: look.bits.ragged,
            sun: light.sun,
            toward_sun: light.toward_sun,
            sky_high: [0, 2, 4].map(|side| light.sky[side].extend(0.0)),
            sky_low: [1, 3, 5].map(|side| light.sky[side].extend(0.0)),
        }
    }
}

impl SharedLook {
    fn of(pour: Pour, film: &Film, detail: &Detail) -> Self {
        let look = &look().cloud;
        let (x, y, z) = film.voxels;
        let voxels = Vec3::new(x as f32, y as f32, z as f32);
        Self {
            voxels,
            across: film.across as f32,
            size: film.size_m,
            down: film.down as f32,
            foot: film.foot,
            burning_down: film.burning_down as f32,
            blocks: voxels / film.block as f32,
            level: detail.level as f32,
            burning: film.burning as f32,
            light_power: look.light_power,
            lump_m: look.lump_m.into(),
            lump_depth: look.lump_depth.into(),
            worn_depth: look.worn_depth,
            fire_cover: look.fire_cover,
            lump_shade: look.lump_shade.into(),
            fire_lumps: look.fire_lumps.into(),
            fire_shade: look.fire_shade.into(),
            soil_shows: look.soil_shows.into(),
            cool: look.cool,
            fine_rim: look.fine_rim,
            warm: look.warm,
            fine_core: look.fine_core,
            hot: look.hot,
            fine_shade: look.fine_shade,
            warm_at: look.warm_at.into(),
            hot_at: look.hot_at.into(),
            fine_repeats: look.fine_repeats.into(),
            fine_relief: look.fine_relief,
            fine_fire: look.fine_fire,
            thin_more: look.thin_more,
            fine_damped: pour.fine_damped(),
        }
    }
}

impl Cloud {
    /// The cloud `filmed`, thrown by `blast` `age` seconds ago, from its film.
    fn of(blast: &Blast, filmed: &Filmed, age: f32, film: &Film) -> Self {
        let life = look().life(filmed.pour);
        let size = blast.size;
        let t = Clock::of(filmed.pour).at_size_1(size, age);
        let (frame, toward_next) = film.at(t);
        let (now, next) = (film.frames[frame], film.frames[frame + 1]);
        let gone = ramp(life.thins_from * life.stands_s, life.stands_s, t);
        let in_box = |share: Vec3| (share - film.foot) * film.size_m * now.grown;
        let (low, high) = (in_box(now.holds.0), in_box(now.holds.1));
        let at = blast.at + drift(filmed.pour, size, age);

        let light = light();
        let middle = at + filmed.axes * (0.5 * (low + high)) * size;
        let (flash_cd, flash_at) = filmed.flash.gives(age);
        let flash = flash_at - middle;
        let half = 0.5 * (high.x - low.x) * size;
        // As bright as at the middle of a ball of its width, or the flash inside it would have no bound.
        let flash_cd_m2 =
            flash_cd / (std::f32::consts::PI * (flash.length_squared() + half * half / 3.0));
        let flash_way = flash.normalize_or_zero();
        // The light that comes along a side reaches deep, that which slants little: hence the squares.
        let reaching = |way: Vec3| {
            light.sky_on(way)
                + light.sun * filmed.sunlit * way.dot(light.toward_sun).max(0.0).powi(2)
                + flash_cd_m2 * way.dot(flash_way).max(0.0).powi(2)
        };
        let axes = [filmed.axes.x_axis, filmed.axes.y_axis, filmed.axes.z_axis];
        let (from_high, from_low) = (axes.map(reaching), axes.map(|way| reaching(-way)));
        let mean = (from_high.iter().chain(&from_low)).sum::<Vec3>() / 6.0;
        let evened = |side: Vec3| side.lerp(mean, life.even).extend(0.0);

        let share = filmed.thick(age);
        let left = 1.0 - gone;
        let dense = now.dense + (next.dense - now.dense) * toward_next;
        Self {
            world_from_box: filmed.axes,
            box_from_world: filmed.axes.inverse(),
            at,
            scale: size,
            low,
            frame: frame as f32,
            high,
            toward_next,
            from_high: from_high.map(evened),
            from_low: from_low.map(evened),
            sun: filmed.axes.transpose() * light.toward_sun,
            grown: now.grown,
            smoke: filmed.smoke,
            next_grown: next.grown,
            soil: filmed.soil,
            // The film's is per metre of its largest box; a smaller one is as thick over fewer metres.
            thickest: film.thickest / now.grown * share,
            fire_cd_m2: filmed.fire_cd_m2,
            brightest: film.brightest / now.grown * filmed.fire,
            left,
            worn: gone * life.wears,
            // Fire hides too, and `dense` does not count it.
            longer: if frame < film.burning as usize {
                1.0
            } else {
                let voxel_m = film.size_m.x * now.grown / film.voxels.0 as f32;
                (LONGER_UNDER / (dense * share * left * voxel_m)).clamp(1.0, LONGEST_STEP)
            },
        }
    }

    fn fills(&self) -> (Aabb, Affine3A) {
        (
            Aabb::from_min_max(self.low, self.high),
            Affine3A::from_mat3_translation(self.world_from_box * self.scale, self.at),
        )
    }
}

impl Shade {
    /// The box the shader draws it in, whichever way round that stands on its axis.
    fn fills(&self) -> (Aabb, Affine3A) {
        let across = SHADE_REACHES * self.radius * std::f32::consts::SQRT_2;
        let turned = Quat::from_rotation_arc(Vec3::Z, self.toward_sun);
        (
            Aabb::from_min_max(
                Vec3::new(-across, -across, -self.reach),
                Vec3::new(across, across, self.radius),
            ),
            Affine3A::from_rotation_translation(turned, self.at),
        )
    }
}

/// How far the wind has carried a cloud of `size`.
fn drift(pour: Pour, size: f32, age: f32) -> Vec3 {
    let life = look().life(pour);
    look().cloud.wind_mps * life.drifts * (age - life.drifts_after_s * size.sqrt()).max(0.0)
}

/// A ball of a cloud, which throws its shade: from where the cloud was thrown to its middle, m; its radius, m;
/// and the most it takes of the sun.
type Ball = (Vec3, f32, f32);

/// The shade of a cloud. Dust that lies on the ground throws none, nor does fire without smoke.
fn shades(blast: &Blast, filmed: &Filmed, age: f32, film: &Film) -> Vec<Shade> {
    let (light, size) = (light(), blast.size);
    let t = Clock::of(filmed.pour).at_size_1(size, age);
    let (balls, there) = match filmed.pour {
        Pour::Earth | Pour::Wall => of_burst(filmed, film, size, t),
        Pour::Brake | Pour::Plain => of_shot(filmed, size, t),
        Pour::Ring => return Vec::new(),
    };
    if filmed.thick == 0.0 {
        return Vec::new();
    }
    let there = there * filmed.thick(age).min(1.0);
    // Of the ground's light it takes the sun's share alone.
    let sun = (light.sun * filmed.sunlit * light.toward_sun.y).element_sum();
    let of_sun = sun / (sun + light.sky[2].element_sum());
    let throws = |(off, radius, takes): Ball| Shade {
        at: blast.at + drift(filmed.pour, size, age) + off,
        radius,
        toward_sun: light.toward_sun,
        takes: takes * there * of_sun,
        // To the ground on a level field, and as much again for a slope that falls away.
        reach: 2.0 * (filmed.above + off.y.max(0.0)) / light.toward_sun.y,
    };
    balls.into_iter().map(throws).collect()
}

/// The foot and the head of a burst's cloud, which grow with the film's box, and how much of them there is.
fn of_burst(filmed: &Filmed, film: &Film, size: f32, t: f32) -> (Vec<Ball>, f32) {
    let (look, stands) = (&look().shade, look().life(filmed.pour).stands_s);
    let (frame, toward_next) = film.at(t);
    let (now, next) = (film.frames[frame].grown, film.frames[frame + 1].grown);
    let whole = film.size_m * (now + (next - now) * toward_next) * size;
    let ball = |ball: Vec3| {
        let height = ball.x * whole.y * (1.0 - film.foot.y);
        (filmed.rises * height, ball.y * 0.5 * whole.x, ball.z)
    };
    let there =
        ramp(look.comes_s.0, look.comes_s.1, t) * (1.0 - ramp(look.thins_from * stands, stands, t));
    (vec![ball(look.low), ball(look.high)], there)
}

/// The gas ahead of a muzzle, and that on each side of a brake, likewise.
fn of_shot(filmed: &Filmed, size: f32, t: f32) -> (Vec<Ball>, f32) {
    let look = &look().gas_shade;
    let ball = |way: Vec3, ball: Vec3| {
        let radius = (ball.y + look.widens_mps * t) * size;
        (way * ball.x * size, radius, ball.z)
    };
    let mut balls = vec![ball(-filmed.axes.z_axis, look.ahead)];
    if filmed.pour == Pour::Brake {
        balls.extend([-1.0, 1.0].map(|side| ball(filmed.axes.x_axis * side, look.aside)));
    }
    let there = ramp(0.0, look.whole_at_s, t) * (1.0 - ramp(look.thins_s.0, look.thins_s.1, t));
    (balls, there)
}

fn extract(
    blasts: Extract<Res<Blasts>>,
    time: Extract<Res<Time<Virtual>>>,
    settings: Extract<Option<Res<Settings>>>,
    mut drawn: ResMut<Drawn>,
) {
    let drawn = &mut *drawn;
    // The effect harnesses have no settings, and draw the best.
    let detail = Detail::from((settings.as_ref()).map_or(SmokeDetail::High, |all| all.smoke));
    if detail.level != drawn.detail.level {
        for pour in Pour::ALL {
            let film = &drawn.films[pour as usize];
            drawn.shared[pour as usize] = SharedLook::of(pour, film, &detail).into();
        }
    }
    drawn.detail = detail;
    drawn.places.clear();
    drawn.filled.clear();
    drawn.clouds.all.clear();
    drawn.pours.clear();
    drawn.shades.all.clear();
    drawn.bits.all.clear();
    drawn.thrown.clear();
    for blast in &blasts.live {
        let age = blast.age(time.elapsed_secs_f64());
        drawn.places.push(blast.at);
        let mut thrown = Thrown::of(age);
        let mut count = blast.bits.len();
        let step = match &blast.kind {
            Kind::Cloud(filmed) => {
                let film = &drawn.films[filmed.pour as usize];
                let cloud = Cloud::of(blast, filmed, age, film);
                let shades = shades(blast, filmed, age, film);
                drawn.filled.push(cloud.fills());
                drawn.filled.extend(shades.iter().map(Shade::fills));
                drawn.clouds.all.push(cloud);
                drawn.pours.push(filmed.pour);
                drawn.shades.all.extend(shades);
                thrown.sun *= filmed.sunlit;
                thrown.keeps = look().bits.keeps;
                // What lies on the ground sinks into it over the cloud's last second.
                thrown.left = 1.0 - ramp(blast.stands_s() - 1.0, blast.stands_s(), age);
                count =
                    (blast.bits).partition_point(|bit| bit.radius() >= drawn.detail.least_clod_m);
                Step::Clods
            }
            Kind::Jets { sunlit } => {
                thrown.sun *= *sunlit;
                let (from, to) = look().jets.fades_s;
                thrown.left = 1.0 - ramp(from, to, Clock::Thrown.at_size_1(blast.size, age));
                Step::Jets
            }
            Kind::Flash(_) => Step::Embers,
        };
        if count > 0 {
            drawn.bits.all.push(thrown);
            drawn.thrown.push((blast.name, step, count as u32));
            (drawn.stored.entry(blast.name)).or_insert_with(|| blast.bits.clone().into());
        }
    }
    (drawn.stored).retain(|name, _| blasts.live.iter().any(|blast| blast.name == *name));
}

#[derive(Resource)]
struct Passes {
    cloud: Handle<Shader>,
    bits: Handle<Shader>,
    even: Sampler,
    round_and_round: Sampler,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Step {
    Shade,
    Look,
    LayOver,
    Clods,
    Jets,
    Embers,
}

impl Step {
    /// Whether it draws a blast's bits, and not a cloud.
    fn one_by_one(self) -> bool {
        matches!(self, Self::Clods | Self::Jets | Self::Embers)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    step: Step,
    shrink: u32,
    /// The view's own, which all but the first two steps draw into and all read the depth of.
    samples: u32,
    onto: TextureFormat,
}

fn init(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>) {
    let smooth = |address: AddressMode| {
        device.create_sampler(&SamplerDescriptor {
            label: Some("blast"),
            address_mode_u: address,
            address_mode_v: address,
            address_mode_w: address,
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..default()
        })
    };
    commands.insert_resource(Passes {
        cloud: assets.load("shaders/blast_cloud.wesl"),
        bits: assets.load("shaders/blast_bits.wesl"),
        even: smooth(AddressMode::ClampToEdge),
        round_and_round: smooth(AddressMode::Repeat),
    });
}

/// What all steps read: the view, and how far off its solid things are.
fn scene_layout(multisampled: bool) -> BindGroupLayoutDescriptor {
    let depth = if multisampled {
        texture_depth_2d_multisampled()
    } else {
        texture_depth_2d()
    };
    BindGroupLayoutDescriptor::new(
        "blast_scene",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (uniform_buffer::<ViewUniform>(true), depth),
        ),
    )
}

fn one_layout<T: ShaderType + 'static>(name: &'static str) -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        name,
        &BindGroupLayoutEntries::single(ShaderStages::VERTEX_FRAGMENT, uniform_buffer::<T>(true)),
    )
}

fn film_layout() -> BindGroupLayoutDescriptor {
    let picture = || texture_3d(TextureSampleType::Float { filterable: true });
    BindGroupLayoutDescriptor::new(
        "blast_film",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer::<SharedLook>(false),
                picture(),
                picture(),
                picture(),
                picture(),
                picture(),
                picture(),
                sampler(SamplerBindingType::Filtering),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    )
}

fn picture_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "blast_picture",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    )
}

fn bits_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "blast_bits",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (
                uniform_buffer::<Thrown>(true),
                storage_buffer_read_only::<Vec<Bit>>(false),
            ),
        ),
    )
}

impl SpecializedRenderPipeline for Passes {
    type Key = Key;

    fn specialize(&self, key: Key) -> RenderPipelineDescriptor {
        let (name, define, vertex, fragment) = match key.step {
            Step::Shade => ("blast_shade", Some("SHADE"), "shade_box", "shade"),
            Step::Look => ("blast_look", Some("LOOK"), "look_box", "look"),
            Step::LayOver => ("blast_lay_over", Some("LAY_OVER"), "everywhere", "lay_over"),
            Step::Clods => ("blast_clods", None, "clod", "earth"),
            Step::Jets => ("blast_jets", None, "jet", "dust"),
            Step::Embers => ("blast_embers", None, "ember", "fire"),
        };
        let mut layout = vec![scene_layout(key.samples > 1)];
        match key.step {
            Step::Shade => layout.push(one_layout::<Shade>("blast_shade")),
            Step::Look => layout.extend([one_layout::<Cloud>("blast_cloud"), film_layout()]),
            Step::LayOver => layout.push(picture_layout()),
            Step::Clods | Step::Jets | Step::Embers => layout.push(bits_layout()),
        }
        let into_picture = matches!(key.step, Step::Shade | Step::Look);
        let one_by_one = key.step.one_by_one();
        let mut shader_defs: Vec<ShaderDefVal> = define.map(Into::into).into_iter().collect();
        if key.samples > 1 && !one_by_one {
            shader_defs.push("MULTISAMPLED".into());
        }
        let shader = if one_by_one { &self.bits } else { &self.cloud };
        let mut constants = Vec::new();
        if !one_by_one {
            constants.push(("SHRINK".into(), f64::from(key.shrink)));
        }
        if key.step == Step::Shade {
            constants.push(("SHADE_REACHES".into(), f64::from(SHADE_REACHES)));
        }
        RenderPipelineDescriptor {
            label: Some(name.into()),
            layout,
            vertex: VertexState {
                shader: shader.clone(),
                shader_defs: shader_defs.clone(),
                entry_point: Some(vertex.into()),
                constants: constants.clone(),
                buffers: Vec::new(),
            },
            primitive: PrimitiveState {
                topology: if one_by_one {
                    PrimitiveTopology::TriangleStrip
                } else {
                    PrimitiveTopology::TriangleList
                },
                // The far sides of a box, so that the eye may stand inside it.
                cull_mode: into_picture.then_some(Face::Front),
                ..default()
            },
            // The transparent pass's own attachment; `lay_over` weighs the depth itself.
            depth_stencil: (!into_picture).then_some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(if one_by_one {
                    CompareFunction::GreaterEqual
                } else {
                    CompareFunction::Always
                }),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: if into_picture { 1 } else { key.samples },
                ..default()
            },
            fragment: Some(FragmentState {
                shader: shader.clone(),
                shader_defs,
                entry_point: Some(fragment.into()),
                targets: vec![Some(ColorTargetState {
                    format: if into_picture {
                        PICTURE_FORMAT
                    } else {
                        key.onto
                    },
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                constants,
            }),
            ..default()
        }
    }
}

/// The pipelines a view asks for, whether or not a blast shows: so the warm-up builds them.
#[derive(Component)]
struct Pipelines {
    shade: CachedRenderPipelineId,
    look: CachedRenderPipelineId,
    lay_over: CachedRenderPipelineId,
    clods: CachedRenderPipelineId,
    jets: CachedRenderPipelineId,
    embers: CachedRenderPipelineId,
}

/// On a view that draws a battlefield where a blast shows.
#[derive(Component)]
struct Shows {
    /// Whether a cloud or its shade lies in what the view sees.
    clouds: bool,
}

/// What a view draws the clouds it sees into.
#[derive(Component)]
struct Picture(TextureView);

#[derive(Component)]
struct Groups {
    scene: BindGroup,
    /// None where no cloud is seen, and while the film is on its way to the card.
    clouds: Option<CloudGroups>,
    /// Beside [`Drawn::thrown`].
    bits: Vec<BindGroup>,
}

struct CloudGroups {
    picture: BindGroup,
    shades: BindGroup,
    clouds: BindGroup,
    /// Beside [`Pour::ALL`].
    films: Vec<BindGroup>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "what is drawn, the pipelines and the phase of every view"
)]
fn queue(
    mut commands: Commands,
    drawn: Res<Drawn>,
    passes: Res<Passes>,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<Passes>>,
    draw_functions: Res<DrawFunctions<Transparent3d>>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
    views: Query<
        (
            Entity,
            &ExtractedView,
            &Msaa,
            &Frustum,
            Option<&RenderLayers>,
        ),
        With<MainPassDepth>,
    >,
) {
    for (entity, view, msaa, frustum, layers) in &views {
        let mut ask = |step, shrink| {
            let key = Key {
                step,
                shrink,
                samples: msaa.samples(),
                onto: view.target_format,
            };
            pipelines.specialize(&cache, &passes, key)
        };
        // Those of the other detail too, so that a change of the setting builds nothing in a match.
        for detail in SmokeDetail::ORDER {
            for step in [Step::Shade, Step::Look, Step::LayOver] {
                ask(step, Detail::from(detail).shrink);
            }
        }
        let shrink = drawn.detail.shrink;
        let asked = Pipelines {
            shade: ask(Step::Shade, shrink),
            look: ask(Step::Look, shrink),
            lay_over: ask(Step::LayOver, shrink),
            clods: ask(Step::Clods, 1),
            jets: ask(Step::Jets, 1),
            embers: ask(Step::Embers, 1),
        };
        let lay_over = asked.lay_over;
        commands.entity(entity).insert(asked);
        let eye = view.world_from_view.translation();
        let nearest = (drawn.places.iter().copied())
            .min_by(|a, b| (eye.distance_squared(*a)).total_cmp(&eye.distance_squared(*b)));
        let (Some(nearest), Some(phase), true) = (
            nearest,
            phases.get_mut(&view.retained_view_entity),
            sees_battlefield(layers),
        ) else {
            // No blast stands, the view has not drawn yet, or it is of another room.
            commands.entity(entity).remove::<(Shows, Picture, Groups)>();
            continue;
        };
        commands.entity(entity).insert(Shows {
            clouds: (drawn.filled.iter())
                .any(|(filled, stands)| frustum.intersects_obb(filled, stands, true, false)),
        });
        phase.add_transient(Transparent3d {
            sorting_info: TransparentSortingInfo3d::Sorted {
                mesh_center: nearest,
                depth_bias: 0.0,
            },
            distance: 0.0,
            pipeline: lay_over,
            // The view itself: no mesh has its name, so the batching passes over the item.
            entity: (entity, view.retained_view_entity.main_entity),
            draw_function: draw_functions.read().id::<LayOver>(),
            batch_range: 0..1,
            extra_index: PhaseItemExtraIndex::None,
            indexed: false,
        });
    }
}

fn prepare(
    mut commands: Commands,
    mut drawn: ResMut<Drawn>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut textures: ResMut<TextureCache>,
    views: Query<(Entity, &ExtractedCamera, &Shows)>,
) {
    let drawn = &mut *drawn;
    drawn.clouds.send(&device, &queue);
    drawn.shades.send(&device, &queue);
    drawn.bits.send(&device, &queue);
    for shared in &mut drawn.shared {
        if shared.buffer().is_none() {
            shared.write_buffer(&device, &queue);
        }
    }
    for bits in drawn.stored.values_mut() {
        if bits.buffer().is_none() {
            bits.write_buffer(&device, &queue);
        }
    }
    for (view, camera, shows) in &views {
        let size = (camera.physical_target_size).filter(|size| size.min_element() > 0);
        let Some(size) = size.filter(|_| shows.clouds) else {
            commands.entity(view).remove::<Picture>();
            continue;
        };
        let picture = textures.get(
            &device,
            TextureDescriptor {
                label: Some("blast_picture"),
                size: size
                    .map(|side| side.div_ceil(drawn.detail.shrink))
                    .to_extents(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: PICTURE_FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        );
        commands.entity(view).insert(Picture(picture.default_view));
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "this frame's data, the film, the layouts and the views that show it"
)]
fn bind(
    mut commands: Commands,
    drawn: Res<Drawn>,
    passes: Res<Passes>,
    pictures: Res<Pictures>,
    images: Res<RenderAssets<GpuImage>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    view_uniforms: Res<ViewUniforms>,
    views: Query<(Entity, Option<&Picture>, &Msaa, &ViewPrepassTextures), With<Shows>>,
) {
    let Some(view_binding) = view_uniforms.uniforms.binding() else {
        return; // The first frame's uniforms are not up yet.
    };
    let layout = |descriptor| cache.get_bind_group_layout(&descriptor);
    let of_film = |pour: Pour| {
        let film = &pictures.films[pour as usize];
        let picture = |handle: &Handle<Image>| Some(&images.get(handle)?.texture_view);
        Some(device.create_bind_group(
            "blast_film",
            &layout(film_layout()),
            &BindGroupEntries::sequential((
                drawn.shared[pour as usize].binding()?,
                picture(&film.thickness)?,
                // The shader reads no glow of a film that has none.
                picture(film.glow.as_ref().unwrap_or(&film.thickness))?,
                picture(&film.light_high)?,
                picture(&film.light_low)?,
                picture(&film.filled)?,
                picture(&pictures.heaps)?,
                &passes.even,
                &passes.round_and_round,
            )),
        ))
    };
    for (view, picture, msaa, prepass) in &views {
        let depth = prepass
            .depth_only_view()
            .expect("the player's camera copies its main pass's depth (`scene_depth`)");
        // The warm-up waits for the film; its first pictures come before that.
        let clouds = picture.and_then(|picture| {
            let films: Option<Vec<_>> = Pour::ALL.into_iter().map(of_film).collect();
            Some(CloudGroups {
                picture: device.create_bind_group(
                    "blast_picture",
                    &layout(picture_layout()),
                    &BindGroupEntries::sequential((&picture.0, &passes.even)),
                ),
                shades: device.create_bind_group(
                    "blast_shade",
                    &layout(one_layout::<Shade>("blast_shade")),
                    &BindGroupEntries::single(drawn.shades.buffer.binding()?),
                ),
                clouds: device.create_bind_group(
                    "blast_cloud",
                    &layout(one_layout::<Cloud>("blast_cloud")),
                    &BindGroupEntries::single(drawn.clouds.buffer.binding()?),
                ),
                films: films?,
            })
        });
        let bits = (drawn.thrown.iter())
            .filter_map(|(name, ..)| {
                Some(device.create_bind_group(
                    "blast_bits",
                    &layout(bits_layout()),
                    &BindGroupEntries::sequential((
                        drawn.bits.buffer.binding()?,
                        drawn.stored[name].binding()?,
                    )),
                ))
            })
            .collect();
        commands.entity(view).insert(Groups {
            scene: device.create_bind_group(
                "blast_scene",
                &layout(scene_layout(msaa.samples() > 1)),
                &BindGroupEntries::sequential((view_binding.clone(), depth)),
            ),
            clouds,
            bits,
        });
    }
}

fn look_through(
    view: ViewQuery<(
        &ExtractedCamera,
        &Pipelines,
        &Picture,
        &Groups,
        &ViewUniformOffset,
        &ExtractedView,
        Option<&MainPassResolutionOverride>,
    )>,
    drawn: Res<Drawn>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (camera, pipelines, picture, groups, view_at, extracted, scaled) = view.into_inner();
    let (Some(full), Some(clouds)) = (camera.physical_target_size, &groups.clouds) else {
        return; // The film has not loaded, and a camera without a target has no picture.
    };
    let ready = |id| ready_pipeline(cache.get_render_pipeline_state(id), "blast cloud");
    let size = scaled.map_or(full, |size| size.0).as_vec2() / drawn.detail.shrink as f32;
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let time_span = diagnostics.time_span(ctx.command_encoder(), "blast_look");
    {
        // Cleared also before the shaders have loaded: it is laid over all the same.
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("blast_look"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &picture.0,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(LinearRgba::NONE.into()),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        if let (Some(shade), Some(look)) = (ready(pipelines.shade), ready(pipelines.look)) {
            pass.set_viewport(0.0, 0.0, size.x, size.y, 0.0, 1.0);
            pass.set_bind_group(0, &groups.scene, &[view_at.offset]);
            pass.set_pipeline(shade);
            for offset in &drawn.shades.offsets {
                pass.set_bind_group(1, &clouds.shades, &[*offset]);
                pass.draw(0..36, 0..1);
            }
            pass.set_pipeline(look);
            let eye = extracted.world_from_view.translation();
            let of_films = drawn.clouds.offsets.iter().zip(&drawn.pours);
            let mut farthest_first: Vec<_> = drawn.clouds.all.iter().zip(of_films).collect();
            farthest_first.sort_by(|(a, _), (b, _)| {
                (eye.distance_squared(b.at)).total_cmp(&eye.distance_squared(a.at))
            });
            for (_, (offset, pour)) in farthest_first {
                pass.set_bind_group(1, &clouds.clouds, &[*offset]);
                pass.set_bind_group(2, &clouds.films[*pour as usize], &[]);
                pass.draw(0..36, 0..1);
            }
        }
    }
    time_span.end(ctx.command_encoder());
}

/// One view's blasts: the clods and jets, the picture of the clouds over them, and what glows over that.
struct LayOver;

impl RenderCommand<Transparent3d> for LayOver {
    type Param = (SRes<PipelineCache>, SRes<Drawn>);
    type ViewQuery = (Read<Pipelines>, Read<Groups>, Read<ViewUniformOffset>);
    type ItemQuery = ();

    fn render<'w>(
        _: &Transparent3d,
        (pipelines, groups, view_at): ROQueryItem<'w, '_, Self::ViewQuery>,
        _: Option<()>,
        (cache, drawn): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let (cache, drawn) = (cache.into_inner(), drawn.into_inner());
        let ready = |id| ready_pipeline(cache.get_render_pipeline_state(id), "blast");
        let (Some(clods), Some(jets), Some(lay_over), Some(embers)) = (
            ready(pipelines.clods),
            ready(pipelines.jets),
            ready(pipelines.lay_over),
            ready(pipelines.embers),
        ) else {
            return RenderCommandResult::Skip; // The shaders have not loaded yet.
        };
        pass.set_bind_group(0, &groups.scene, &[view_at.offset]);
        draw_bits(pass, clods, (groups, drawn), Step::Clods);
        draw_bits(pass, jets, (groups, drawn), Step::Jets);
        if let Some(clouds) = &groups.clouds {
            pass.set_render_pipeline(lay_over);
            pass.set_bind_group(1, &clouds.picture, &[]);
            pass.draw(0..3, 0..1);
        }
        draw_bits(pass, embers, (groups, drawn), Step::Embers);
        RenderCommandResult::Success
    }
}

/// All that `step` draws.
fn draw_bits<'w>(
    pass: &mut TrackedRenderPass<'w>,
    pipeline: &'w RenderPipeline,
    (groups, drawn): (&'w Groups, &'w Drawn),
    step: Step,
) {
    pass.set_render_pipeline(pipeline);
    let all = groups.bits.iter().zip(&drawn.thrown);
    for ((group, (_, of, count)), offset) in all.zip(&drawn.bits.offsets) {
        if *of == step {
            pass.set_bind_group(1, group, &[*offset]);
            pass.draw(0..4, 0..*count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vfx::blast::STILL;
    use crate::vfx::gpu_layout_tests::{rust_lanes, shader, wgsl_lanes};

    /// The names of a shader's struct, and its size by WGSL's own rules for a uniform.
    fn wgsl(file: &str, name: &str) -> (Vec<String>, u64) {
        let (mut names, mut end, mut widest) = (Vec::new(), 0_u64, 4);
        for (name, ty) in wgsl_lanes(&shader(file), name) {
            let (size, align) = match ty.as_str() {
                "f32" => (4, 4),
                "vec2<f32>" => (8, 8),
                "vec3<f32>" => (12, 16),
                "mat3x3<f32>" | "array<vec4<f32>, 3>" => (48, 16),
                _ => panic!("{file}: {name} is of a kind this test does not know: {ty}"),
            };
            end = end.next_multiple_of(align) + size;
            widest = widest.max(align);
            names.push(name);
        }
        (names, end.next_multiple_of(widest))
    }

    /// Both sides of each uniform declare the same fields in the same order. Nothing else checks a
    /// WESL block against the struct written into it, so one added or moved on one side alone would
    /// turn every later number into another.
    #[test]
    fn the_shaders_read_what_is_written() {
        let film = Film::shipped(Pour::Earth);
        let filmed = Filmed {
            thick: 1.0,
            ..Filmed::of_burst(Pour::Earth, Mat3::IDENTITY, Vec3::ZERO, 1.0, 1.0)
        };
        let blast = Blast {
            name: 1,
            since_s: 0.0,
            at: Vec3::ZERO,
            size: 1.0,
            bits: Vec::new(),
            kind: Kind::Jets { sunlit: 1.0 },
        };
        let cloud = Cloud::of(&blast, &filmed, 1.0, &film);
        let shade = &shades(&blast, &filmed, 1.0, &film)[0];
        let shared = SharedLook::of(Pour::Earth, &film, &SmokeDetail::High.into());
        let thrown = Thrown::of(1.0);
        let (clouds, bits) = ("blast_cloud.wesl", "blast_bits.wesl");
        for (rust, size, file, name) in [
            (rust_lanes(&cloud), Cloud::min_size(), clouds, "Cloud"),
            (rust_lanes(&shared), SharedLook::min_size(), clouds, "Film"),
            (rust_lanes(shade), Shade::min_size(), clouds, "Shade"),
            (rust_lanes(&thrown), Thrown::min_size(), bits, "Thrown"),
            (rust_lanes(&STILL), Bit::min_size(), bits, "Bit"),
        ] {
            assert_eq!((rust, size.get()), wgsl(file, name), "{file}: {name}");
        }
    }
}
