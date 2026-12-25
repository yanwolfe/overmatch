//! The warm-up: every render pipeline a match draws with is built behind the loading screen.
//!
//! Bevy builds a pipeline the first time something is drawn with it. On macOS it does so on the
//! thread that asked (`create_pipeline_task`, bevy_render 0.20.1), so a pipeline first asked for in
//! a match is a freeze; elsewhere the thing that asked goes undrawn until the pipeline is built.
//!
//! - **The rig.** [`Rig`] stands under the map once what it draws has loaded ([`raise`]). Every
//!   module that draws in a match observes `Add<Rig>` and puts its own specimens under it ([`group`],
//!   [`show`]), made by the functions that make the live ones; [`Glbs`] reads what they take from the
//!   view glbs. They come into view a few a frame ([`reveal`]).
//! - **The end** is seen, never timed: the rig falls once each specimen has its pipeline in some
//!   view, no pipeline is waiting, and nothing has moved for [`SETTLED_FRAMES`] ([`Quiet`]). Until
//!   the first one falls the net client is on its loading screen and holds no link and no seat
//!   ([`WarmUp::over`]). A frame the player's camera does not draw, as in a minimised window, counts
//!   for nothing. Not checked: a specimen's other views, the optic's mask (a UI node) and the faces
//!   of the muzzle light's shadow, which are asked for in the same frames as the rest.
//! - **A pipeline that cannot be built** while a rig stands is a bug, so the game stops and names it:
//!   at once when Bevy gives it up, after [`STUCK_AFTER`] when it or a specimen waits for something
//!   that never comes.
//! - **A new rig** stands whenever the player's settings ask for pipelines none has drawn
//!   ([`Keys`]), in a match too.
//! - **A pipeline built after that** is one the specimens lack: the log names it once, with what
//!   draws it ([`read_mail`]). The debug view's lines are left to it on purpose: they are a
//!   developer's, and the first press of G may hitch.
//!
//! Mounted by the two clients, offline and online. The server and a headless client draw nothing and
//! have none of it.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::pbr::{SpecializedMaterialPipelineCache, SpecializedShadowMaterialPipelineCache};
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_resource::{
    CachedPipeline, CachedPipelineState, PipelineCache, PipelineDescriptor,
};
use bevy::render::sync_world::MainEntity;
use bevy::render::view::Msaa;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::shader::{Shader, ShaderCacheError, ShaderDefVal};

use crate::assets::{PresentationLoads, required_loaded};
use crate::geometry_lod::GeometryLodChains;
use crate::render_policy::{LightProfile, VisualScope};
use crate::view::PlayerView;

pub(crate) mod glbs;
pub(crate) use glbs::{Authored, Glbs};
#[cfg(test)]
mod pipeline;
#[cfg(test)]
pub(crate) use pipeline::Pipeline;

/// Resolution: where the rig stands: under every surface that could show or be shadowed by a
/// specimen (the ground lies near y = 0), and inside the camera's 1000 m far plane.
const UNDER_THE_MAP: Vec3 = Vec3::new(0.0, -400.0, 0.0);
/// Resolution: the specimens' scale. The widest, a tile of ground, is centimetres across at it, so
/// from the player's camera none covers a pixel.
const SPECIMEN_SCALE: f32 = 1.0e-4;
/// Resolution: how many specimens come into view in one frame. On macOS the frame that asks for a
/// pipeline builds it, and the link sends nothing meanwhile: a rig raised in a match asks for one new
/// pipeline a specimen, 0.1 s each (MEASURED, 11 in 1.08 s on an M4 with a cold cache), so DERIVED
/// 0.4 s a frame. When the setting is the sample count, the first of those frames also builds anew
/// everything already on screen, which this does not spread: the two together must stay under the
/// link's 3 s (not measured). Fewer would lengthen every launch by the frames they add.
const AT_ONCE: usize = 4;
/// Resolution: how many drawn frames in a row must find nothing moving before a rig falls. DERIVED:
/// a new material is asked for a pipeline within 3 frames of its spawn (extracted, prepared,
/// retried once where it binds another new asset) and a shadow view within one more; twice that.
const SETTLED_FRAMES: u32 = 8;
/// Resolution: how long a rig may stand with work left and nothing moving before the game stops.
/// ASSUMED longer than any one pipeline takes on the slowest machine we support: it ends a wait for
/// something that never comes, and must never end a slow one. What a rig draws has loaded by then.
/// As long is given, once the loads are in, to what the game itself makes before a rig can stand.
const STUCK_AFTER: Duration = Duration::from_secs(60);
/// Resolution: the most one frame adds to that wait, so that a machine waking from sleep has not
/// used it up.
const LONGEST_FRAME: Duration = Duration::from_secs(1);
/// Resolution: how long the loads may take before the log names one. ASSUMED longer than a healthy
/// launch loads. Nothing ends that wait: a slow disk is not a fault, and a load that fails stops
/// the game itself.
const LONG_WAIT: Duration = Duration::from_secs(20);

/// The settings a rig has been drawn at. Absent where [`plugin`] is not mounted: the headless client.
#[derive(Resource, Default)]
pub(crate) struct WarmUp {
    warmed: Vec<Keys>,
}

impl WarmUp {
    /// Whether nothing is left to wait for: the first rig has fallen, or this app draws nothing.
    pub(crate) fn over(warm_up: Option<&Self>) -> bool {
        warm_up.is_none_or(|warm_up| !warm_up.warmed.is_empty())
    }

    /// One whose first rig has fallen, for a test of what waits for that.
    #[cfg(test)]
    pub(crate) fn finished() -> Self {
        Self {
            warmed: vec![Keys::FIXTURE],
        }
    }

    /// Whether every pipeline `keys` asks for is built. The sample count is in the views' keys
    /// alone, and the sun's shadows are pipelines of their own.
    fn covers(&self, keys: Keys) -> bool {
        self.warmed.iter().any(|warmed| warmed.msaa == keys.msaa)
            && (!keys.sun_casts || self.warmed.iter().any(|warmed| warmed.sun_casts))
    }
}

/// What the player's settings put into the choice of a pipeline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Keys {
    msaa: Msaa,
    sun_casts: bool,
}

#[cfg(test)]
impl Keys {
    /// Fixture: any one setting.
    const FIXTURE: Self = Self {
        msaa: Msaa::Sample4,
        sun_casts: true,
    };
}

/// The specimens' root. Its `Add` asks every module that draws in a match for its specimens.
#[derive(Component)]
#[require(Transform::from_translation(UNDER_THE_MAP), Visibility, FallsWithRig)]
pub(crate) struct Rig {
    keys: Keys,
}

#[cfg(test)]
impl Rig {
    /// One to spawn where [`plugin`], which needs a renderer, is not mounted.
    pub(crate) fn fixture() -> Self {
        Self {
            keys: Keys::FIXTURE,
        }
    }
}

/// Despawned when the rig falls: the rig itself, and a specimen that cannot be its descendant (a UI
/// node is laid out only under UI nodes or as a root).
#[derive(Component, Default)]
pub(crate) struct FallsWithRig;

/// A group of specimens under `rig` that take `scope`, as the live meshes they stand for do.
pub(crate) fn group(commands: &mut Commands, rig: Entity, scope: VisualScope) -> Entity {
    let scale = Transform::from_scale(Vec3::splat(SPECIMEN_SCALE));
    let group = commands.spawn((scope, scale, Visibility::default(), ChildOf(rig)));
    group.id()
}

/// A mesh the rig must see drawn before it falls.
#[derive(Component)]
pub(crate) struct Specimen;

/// What every specimen is besides its mesh and its material: unculled, so every view and light its
/// scope reaches draws it, and hidden until [`reveal`] comes to it.
pub(crate) fn specimen() -> impl Bundle {
    (
        Specimen,
        NoFrustumCulling,
        Transform::IDENTITY,
        Visibility::Hidden,
    )
}

/// A specimen in `group`: `mesh` in `material`.
pub(crate) fn show<M: Material>(
    commands: &mut Commands,
    group: Entity,
    mesh: &Handle<Mesh>,
    material: &Handle<M>,
) {
    commands.spawn((
        specimen(),
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        ChildOf(group),
    ));
}

pub(crate) fn plugin(app: &mut App) {
    let mailbox = Mailbox::default();
    app.init_resource::<WarmUp>()
        .init_resource::<Watch>()
        .insert_resource(mailbox.clone())
        .add_plugins((ExtractResourcePlugin::<Watch>::default(), glbs::plugin))
        .add_systems(
            Update,
            (
                read_mail,
                crate::sky::settled
                    .pipe(raise)
                    .after(crate::settings::ApplySettings),
                reveal,
            )
                .chain(),
        )
        .add_systems(PostUpdate, watch);
    app.sub_app_mut(RenderApp)
        .insert_resource(mailbox)
        .add_systems(Render, look.in_set(RenderSystems::Cleanup));
}

/// Stand a rig for the player's settings, unless one stands for them or has fallen for them, once
/// everything its specimens are made of is there: the loads, then the sky's light, which is in the
/// key of every pipeline the player's view draws with, and the levels of detail, meshes of their
/// own. One that stands for other settings falls first: it would be drawn at these and count for
/// its own.
#[expect(
    clippy::too_many_arguments,
    reason = "everything a rig waits for: the sky, the loads, the view, the sun and what already \
              stands"
)]
fn raise(
    In(sky_settled): In<bool>,
    warm_up: Res<WarmUp>,
    loads: Res<PresentationLoads>,
    chains: Option<Res<GeometryLodChains>>,
    server: Res<AssetServer>,
    views: Query<&Msaa, With<PlayerView>>,
    lights: Query<(&DirectionalLight, &LightProfile)>,
    standing: Query<(Entity, Option<&Rig>), With<FallsWithRig>>,
    time: Res<Time<Real>>,
    mut loading_for: Local<Duration>,
    mut making_for: Local<Duration>,
    mut commands: Commands,
) {
    let Ok(&msaa) = views.single() else {
        return; // No camera yet; `view` reports a second one.
    };
    let sun_casts = lights.iter().any(|(light, profile)| {
        *profile == LightProfile::BattlefieldSun && light.shadow_maps_enabled
    });
    let keys = Keys { msaa, sun_casts };
    let stands = |(_, rig): (_, Option<&Rig>)| rig.is_some_and(|rig| rig.keys == keys);
    if standing.iter().any(stands) {
        return;
    }
    fell(&standing, &mut commands);
    if warm_up.covers(keys) {
        return;
    }
    let loading =
        |(path, asset): &&(String, UntypedHandle)| !required_loaded(&server, path, asset.id());
    if let Some((path, _)) = loads.0.iter().find(loading) {
        let told = *loading_for >= LONG_WAIT;
        *loading_for += time.delta();
        if !told && *loading_for >= LONG_WAIT {
            warn!("warm-up: {LONG_WAIT:?} on the loading screen, and still loading {path}");
        }
        return;
    }
    let unmade = if !sky_settled {
        Some("the sky's light")
    } else if chains.is_none() {
        Some("the tank's levels of detail")
    } else {
        None
    };
    if let Some(unmade) = unmade {
        *making_for += time.delta().min(LONGEST_FRAME);
        assert!(
            *making_for < STUCK_AFTER,
            "warm-up: everything has loaded, and {STUCK_AFTER:?} on the game still lacks {unmade}, \
             which it makes itself"
        );
        return;
    }
    commands.spawn(Rig { keys });
}

/// Bring the next [`AT_ONCE`] specimens into view. Bevy asks for no pipeline for a hidden mesh, so
/// the rig counts it as undrawn and stands until the last one has come.
fn reveal(mut specimens: Query<&mut Visibility, With<Specimen>>) {
    let hidden = specimens
        .iter_mut()
        .filter(|visibility| **visibility == Visibility::Hidden);
    for mut visibility in hidden.take(AT_ONCE) {
        *visibility = Visibility::Inherited;
    }
}

/// Despawn whatever stands.
fn fell(standing: &Query<(Entity, Option<&Rig>), With<FallsWithRig>>, commands: &mut Commands) {
    for (entity, _) in standing {
        commands.entity(entity).despawn();
    }
}

/// What the render world watches.
#[derive(Resource, Clone, Default, PartialEq, ExtractResource)]
#[extract_app(RenderApp)]
enum Watch {
    /// Nothing: the first rig does not stand yet, and what is on screen builds its own pipelines.
    #[default]
    Idle,
    /// A rig and its specimens, as the player's camera draws them.
    Rig {
        rig: Entity,
        specimens: Vec<Entity>,
        view: Entity,
    },
    /// Each new pipeline: the specimens lacked it.
    Late,
}

/// Point the render world at the rig that stands, or at late pipelines when none has to.
fn watch(
    warm_up: Res<WarmUp>,
    rigs: Query<Entity, With<Rig>>,
    specimens: Query<Entity, With<Specimen>>,
    views: Query<Entity, With<PlayerView>>,
    mut watch: ResMut<Watch>,
) {
    let next = match rigs.iter().next() {
        Some(rig) => Watch::Rig {
            rig,
            specimens: specimens.iter().collect(),
            view: views
                .single()
                .expect("`raise` read the one player's view, which lives as long as the client"),
        },
        None if WarmUp::over(Some(&warm_up)) => Watch::Late,
        None => Watch::Idle,
    };
    watch.set_if_neq(next);
}

/// What the render world found, for the main world to read: one store in both worlds.
#[derive(Resource, Clone, Default)]
struct Mailbox(Arc<Mutex<Mail>>);

impl Mailbox {
    fn open(&self) -> MutexGuard<'_, Mail> {
        self.0.lock().expect("a warm-up report panicked")
    }
}

#[derive(Default)]
struct Mail {
    /// The last frame drawn with a rig standing.
    seen: Option<Seen>,
    late: Vec<Late>,
}

/// One frame drawn with a rig standing.
struct Seen {
    rig: Entity,
    /// The specimens no view has a pipeline for.
    undrawn: Vec<Entity>,
    /// Every pipeline still to be built.
    waiting: Vec<String>,
    /// Every pipeline Bevy has given up.
    broken: Vec<String>,
    /// How many pipelines have been asked for.
    asked: usize,
}

/// A pipeline the specimens lacked.
struct Late {
    pipeline: String,
    /// The meshes drawn with it; none for a pipeline that draws no mesh.
    drawn_by: Vec<Entity>,
}

/// The render world's half, after `RenderSystems::Render`, whose `process_pipeline_queue_system`
/// takes this frame's new pipelines into the cache.
fn look(
    watch: Res<Watch>,
    cache: Res<PipelineCache>,
    drawn: Res<SpecializedMaterialPipelineCache>,
    shadows: Res<SpecializedShadowMaterialPipelineCache>,
    drawing: Query<&MainEntity, With<ExtractedCamera>>,
    mailbox: Res<Mailbox>,
    mut known: Local<usize>,
) {
    let asked = cache.pipelines().count();
    let new = std::mem::replace(&mut *known, asked);
    match &*watch {
        Watch::Idle => {}
        Watch::Rig {
            rig,
            specimens,
            view,
        } => {
            // Bevy extracts no camera whose target has no size, a minimised window's. An image is
            // as good a target as the window: an offscreen run draws into one.
            if !drawing.iter().any(|camera| camera.id() == *view) {
                return;
            }
            let has_pipeline = |mesh: MainEntity| {
                drawn.values().any(|view| view.contains_key(&mesh))
                    || shadows.values().any(|view| view.contains_key(&mesh))
            };
            let undrawn = specimens
                .iter()
                .copied()
                .filter(|&mesh| !has_pipeline(mesh.into()));
            let waiting = cache.waiting_pipelines().map(|id| {
                let pipeline = cache.pipelines().nth(id);
                describe(pipeline.expect("a waiting pipeline is in the cache"))
            });
            mailbox.open().seen = Some(Seen {
                rig: *rig,
                undrawn: undrawn.collect(),
                waiting: waiting.collect(),
                broken: cache
                    .pipelines()
                    .filter(|p| given_up(p))
                    .map(describe)
                    .collect(),
                asked,
            });
        }
        Watch::Late => {
            for (id, pipeline) in cache.pipelines().enumerate().skip(new) {
                let meshes = drawn
                    .values()
                    .flat_map(|view| view.iter().map(|(mesh, pipeline)| (mesh, pipeline.id())));
                let casters = shadows.values().flat_map(|view| {
                    view.iter()
                        .map(|(mesh, (pipeline, ..))| (mesh, pipeline.id()))
                });
                let drawn_by = meshes
                    .chain(casters)
                    .filter(|&(_, pipeline)| pipeline == id)
                    .map(|(mesh, _)| mesh.id());
                mailbox.open().late.push(Late {
                    pipeline: describe(pipeline),
                    drawn_by: drawn_by.collect(),
                });
            }
        }
    }
}

/// Whether Bevy will not try `pipeline` again (`PipelineCache::process_pipeline`): its shader does
/// not compile. One that lacks a shader or an import is retried every frame.
fn given_up(pipeline: &CachedPipeline) -> bool {
    matches!(
        pipeline.state,
        CachedPipelineState::Err(
            ShaderCacheError::ProcessShaderError(_) | ShaderCacheError::CreateShaderModule(_)
        )
    )
}

/// `pipeline`'s label, shaders, sample count and what its shaders were built with, and its error if
/// it has one.
fn describe(pipeline: &CachedPipeline) -> String {
    let path = |shader: &Handle<Shader>| {
        shader
            .path()
            .map_or_else(|| "a shader with no file".to_owned(), ToString::to_string)
    };
    let (label, shaders, defs, samples) = match &pipeline.descriptor {
        PipelineDescriptor::RenderPipelineDescriptor(render) => {
            let vertex = &render.vertex;
            let (shaders, defs) = match &render.fragment {
                Some(fragment) => (
                    vec![path(&vertex.shader), path(&fragment.shader)],
                    &fragment.shader_defs,
                ),
                // Depth alone.
                None => (vec![path(&vertex.shader)], &vertex.shader_defs),
            };
            (&render.label, shaders, defs, render.multisample.count)
        }
        PipelineDescriptor::ComputePipelineDescriptor(compute) => (
            &compute.label,
            vec![path(&compute.shader)],
            &compute.shader_defs,
            1,
        ),
        PipelineDescriptor::MeshPipelineDescriptor(mesh) => (
            &mesh.label,
            vec![path(&mesh.mesh.shader)],
            &mesh.mesh.shader_defs,
            mesh.multisample.count,
        ),
    };
    let label = label.as_deref().unwrap_or("a pipeline with no label");
    let defs: Vec<String> = defs.iter().map(def).collect();
    let error = match &pipeline.state {
        CachedPipelineState::Err(error) => format!(": {error}"),
        _ => String::new(),
    };
    format!(
        "{label} ({}, {samples} samples, {}){error}",
        shaders.join(" + "),
        defs.join(" "),
    )
}

fn def(def: &ShaderDefVal) -> String {
    match def {
        ShaderDefVal::Bool(name, true) => name.to_string(),
        ShaderDefVal::Bool(name, false) => format!("!{name}"),
        ShaderDefVal::Int(name, value) => format!("{name}={value}"),
        ShaderDefVal::UInt(name, value) => format!("{name}={value}"),
    }
}

/// How long the rig that stands has had nothing move.
#[derive(Default)]
struct Quiet {
    /// The rig, and how much was undrawn, waiting and asked for when something last moved.
    last: Option<(Entity, [usize; 3])>,
    frames: u32,
    time: Duration,
}

#[derive(PartialEq, Eq, Debug)]
enum Verdict {
    /// Work is left, or was a moment ago.
    Building,
    /// Everything is drawn and built.
    Settled,
    /// Work is left and nothing moves.
    Stuck,
}

impl Quiet {
    /// Count `seen`, the next drawn frame, which took `frame`.
    fn count(&mut self, seen: &Seen, frame: Duration) -> Verdict {
        let left = [seen.undrawn.len(), seen.waiting.len()];
        let now = Some((seen.rig, [left[0], left[1], seen.asked]));
        if self.last != now {
            *self = Self {
                last: now,
                ..default()
            };
            return Verdict::Building;
        }
        self.frames += 1;
        self.time += frame.min(LONGEST_FRAME);
        if left != [0, 0] {
            if self.time >= STUCK_AFTER {
                Verdict::Stuck
            } else {
                Verdict::Building
            }
        } else if self.frames >= SETTLED_FRAMES {
            Verdict::Settled
        } else {
            Verdict::Building
        }
    }
}

/// Fell the rig when its work is done, stop the game when it cannot be, and name each pipeline
/// built too late.
fn read_mail(
    mailbox: Res<Mailbox>,
    standing: Query<(Entity, Option<&Rig>), With<FallsWithRig>>,
    names: Names,
    time: Res<Time<Real>>,
    mut warm_up: ResMut<WarmUp>,
    mut quiet: Local<Quiet>,
    mut commands: Commands,
) {
    let Mail { seen, late } = std::mem::take(&mut *mailbox.open());
    for Late { pipeline, drawn_by } in late {
        warn!(
            "warm-up: a pipeline was first built during play, a freeze or a missing object: \
             {pipeline}, drawn by {}. Give it a specimen",
            names.of(&drawn_by)
        );
    }
    let Some(seen) = seen else {
        return; // No rig stands, or no frame was drawn since the last look.
    };
    let Ok((_, Some(rig))) = standing.get(seen.rig) else {
        return; // Another rig has taken its place.
    };
    assert!(
        seen.broken.is_empty(),
        "warm-up: Bevy cannot build {}",
        seen.broken.join("; ")
    );
    match quiet.count(&seen, time.delta()) {
        Verdict::Building => {}
        Verdict::Stuck => panic!(
            "warm-up: nothing has moved for {STUCK_AFTER:?}. Pipelines that wait: [{}]. Specimens \
             no view draws: {}",
            seen.waiting.join("; "),
            names.of(&seen.undrawn)
        ),
        Verdict::Settled => {
            info!(
                "warm-up: {} pipelines built for {:?}, app_s={:.1}",
                seen.asked,
                rig.keys,
                time.startup().elapsed().as_secs_f64()
            );
            warm_up.warmed.push(rig.keys);
            fell(&standing, &mut commands);
        }
    }
}

/// What the log calls an entity.
#[derive(SystemParam)]
struct Names<'w, 's> {
    names: Query<'w, 's, &'static Name>,
    parents: Query<'w, 's, &'static ChildOf>,
    meshes: Query<'w, 's, &'static Mesh3d>,
}

impl Names<'_, '_> {
    /// Each different name among `entities`, once.
    fn of(&self, entities: &[Entity]) -> String {
        let mut names: Vec<String> = entities.iter().map(|&entity| self.one(entity)).collect();
        names.sort_unstable();
        names.dedup();
        if names.is_empty() {
            return "no mesh".to_owned();
        }
        names.join(", ")
    }

    /// The nearest name on `entity` or above it, and its mesh's file.
    fn one(&self, entity: Entity) -> String {
        let name = std::iter::once(entity)
            .chain(self.parents.iter_ancestors(entity))
            .find_map(|entity| self.names.get(entity).ok());
        let name = name.map_or("an unnamed mesh", Name::as_str);
        match self.meshes.get(entity).ok().and_then(|mesh| mesh.0.path()) {
            Some(file) => format!("{name} ({file})"),
            None => name.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::time::TimeUpdateStrategy;

    use super::*;

    fn seen(rig: Entity, undrawn: usize, waiting: usize, asked: usize) -> Seen {
        Seen {
            rig,
            undrawn: vec![Entity::PLACEHOLDER; undrawn],
            waiting: vec![String::new(); waiting],
            broken: Vec::new(),
            asked,
        }
    }

    const FRAME: Duration = Duration::from_millis(16);

    /// The rig falls only after its work: an empty queue proves nothing while a specimen's textures
    /// load, for its pipeline has not been asked for, nor in the frame a pipeline arrives. The
    /// loading screen relies on it: a rig that falls early leaves the pipeline to the match.
    #[test]
    fn a_rig_settles_only_when_nothing_is_left_and_nothing_moves() {
        let rig = Entity::from_raw_u32(1).unwrap();
        let mut quiet = Quiet::default();
        for _ in 0..SETTLED_FRAMES * 2 {
            assert_eq!(quiet.count(&seen(rig, 1, 0, 5), FRAME), Verdict::Building);
        }
        for _ in 0..SETTLED_FRAMES * 2 {
            assert_eq!(quiet.count(&seen(rig, 0, 1, 6), FRAME), Verdict::Building);
        }
        for _ in 0..SETTLED_FRAMES {
            assert_eq!(quiet.count(&seen(rig, 0, 0, 6), FRAME), Verdict::Building);
        }
        // A pipeline built within the frame that asked for it never waits: the count alone moves.
        for _ in 0..SETTLED_FRAMES {
            assert_eq!(quiet.count(&seen(rig, 0, 0, 7), FRAME), Verdict::Building);
        }
        assert_eq!(quiet.count(&seen(rig, 0, 0, 7), FRAME), Verdict::Settled);
        let next = Entity::from_raw_u32(2).unwrap();
        assert_eq!(
            quiet.count(&seen(next, 0, 0, 7), FRAME),
            Verdict::Building,
            "another rig starts afresh"
        );
    }

    /// A wait for something that never comes ends, and a slow one does not: the clock runs only
    /// while nothing moves, and one long frame, a machine's sleep, cannot use it up. The player
    /// relies on the first for a loading screen that never hangs, on the second for a slow launch.
    #[test]
    fn a_rig_is_stuck_only_after_a_long_wait_with_nothing_moving() {
        let rig = Entity::from_raw_u32(1).unwrap();
        let mut quiet = Quiet::default();
        let slow = STUCK_AFTER / 2;
        for asked in 0..10 {
            for _ in 0..slow.as_secs() {
                let verdict = quiet.count(&seen(rig, 3, 1, asked), Duration::from_secs(1));
                assert_eq!(verdict, Verdict::Building, "something moved in time");
            }
        }
        quiet.count(&seen(rig, 3, 1, 10), FRAME);
        let asleep = quiet.count(&seen(rig, 3, 1, 10), Duration::from_secs(3600));
        assert_eq!(asleep, Verdict::Building, "asleep for an hour");
        let mut waited = LONGEST_FRAME;
        while waited + LONGEST_FRAME < STUCK_AFTER {
            waited += LONGEST_FRAME;
            assert_eq!(
                quiet.count(&seen(rig, 3, 1, 10), LONGEST_FRAME),
                Verdict::Building
            );
        }
        assert_eq!(
            quiet.count(&seen(rig, 3, 1, 10), LONGEST_FRAME),
            Verdict::Stuck
        );
    }

    /// A setting that asks for pipelines no rig drew needs a rig of its own: another sample count,
    /// and shadows turned on after a launch without them. Turning shadows off asks for nothing. The
    /// player relies on it for a match without freezes after a visit to the settings page.
    #[test]
    fn only_a_setting_with_new_pipelines_needs_a_new_rig() {
        let keys = |msaa, sun_casts| Keys { msaa, sun_casts };
        let mut warm_up = WarmUp::default();
        assert!(!WarmUp::over(Some(&warm_up)) && WarmUp::over(None));
        warm_up.warmed.push(keys(Msaa::Off, false));
        assert!(WarmUp::over(Some(&warm_up)));
        assert!(warm_up.covers(keys(Msaa::Off, false)));
        assert!(!warm_up.covers(keys(Msaa::Off, true)), "shadows on");
        assert!(!warm_up.covers(keys(Msaa::Sample4, false)), "more samples");
        warm_up.warmed.push(keys(Msaa::Sample4, true));
        assert!(warm_up.covers(keys(Msaa::Off, true)));
        assert!(warm_up.covers(keys(Msaa::Sample4, false)), "shadows off");
    }

    /// The main world's half over a rig that stands, for a test to report on in the render world's
    /// place.
    fn standing() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<WarmUp>()
            .init_resource::<Mailbox>()
            .add_systems(Update, read_mail);
        let rig = app.world_mut().spawn(Rig::fixture()).id();
        (app, rig)
    }

    /// The client waits while anything is left, and the rig goes with everything that falls with it
    /// once nothing is.
    #[test]
    fn the_warm_up_is_over_when_its_rig_falls() {
        let (mut app, rig) = standing();
        let mesh = app
            .world_mut()
            .spawn((Mesh3d(Handle::default()), ChildOf(rig)))
            .id();
        let node = app.world_mut().spawn(FallsWithRig).id();
        let over = |app: &App| WarmUp::over(Some(app.world().resource::<WarmUp>()));
        let report = |app: &mut App, undrawn: usize| {
            for _ in 0..=SETTLED_FRAMES {
                app.world().resource::<Mailbox>().open().seen = Some(seen(rig, undrawn, 0, 5));
                app.update();
            }
        };
        report(&mut app, 1);
        assert!(!over(&app), "a specimen is not drawn");
        report(&mut app, 0);
        assert!(over(&app));
        for fallen in [rig, mesh, node] {
            assert!(app.world().get_entity(fallen).is_err());
        }
    }

    /// A pipeline Bevy gives up stops the game by name rather than holding the loading screen.
    #[test]
    #[should_panic(expected = "Bevy cannot build fixture pipeline")]
    fn a_broken_pipeline_stops_the_game() {
        let (mut app, rig) = standing();
        app.world().resource::<Mailbox>().open().seen = Some(Seen {
            broken: vec!["fixture pipeline".to_owned()],
            ..seen(rig, 0, 0, 5)
        });
        app.update();
    }

    /// [`raise`] over a player's view whose sky is settled, with nothing left to load.
    fn raising() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<WarmUp>()
            .init_resource::<PresentationLoads>()
            .insert_resource(GeometryLodChains::none())
            .add_systems(Update, (|| true).pipe(raise));
        app.world_mut().spawn((PlayerView, Msaa::Off));
        app
    }

    /// The settings of the rigs that stand after a frame.
    fn raised(app: &mut App) -> Vec<Msaa> {
        app.update();
        let world = app.world_mut();
        let mut rigs = world.query::<&Rig>();
        rigs.iter(world).map(|rig| rig.keys.msaa).collect()
    }

    /// A rig stands only once everything asked for has loaded. Its specimens rely on it: they read
    /// the meshes and materials of glbs that must be whole. A slow disk ends nothing, however long.
    #[test]
    fn no_rig_stands_while_something_loads() {
        let mut app = raising();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(LONGEST_FRAME));
        let pending = app.world().resource::<Assets<Image>>().reserve_handle();
        let load = ("fixture.ktx2".to_owned(), pending.untyped());
        app.world_mut()
            .resource_mut::<PresentationLoads>()
            .0
            .push(load);
        for _ in 0..2 * STUCK_AFTER.as_secs() {
            assert!(raised(&mut app).is_empty());
        }
        app.world_mut()
            .resource_mut::<PresentationLoads>()
            .0
            .clear();
        assert_eq!(raised(&mut app), [Msaa::Off]);
        assert_eq!(raised(&mut app), [Msaa::Off], "one rig, not one a frame");
    }

    /// With everything loaded, what the game makes itself and never comes stops the game by name.
    /// The player and an unattended run rely on it: neither would ever leave the loading screen.
    #[test]
    #[should_panic(expected = "still lacks the tank's levels of detail")]
    fn a_rig_that_waits_for_the_games_own_work_does_not_wait_for_ever() {
        let mut app = raising();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(LONGEST_FRAME));
        app.world_mut().remove_resource::<GeometryLodChains>();
        for _ in 0..2 * STUCK_AFTER.as_secs() {
            assert!(raised(&mut app).is_empty());
        }
    }

    /// A player who steps a setting on and back leaves no rig of the first step: drawn at the
    /// setting they went back to, it would count as warmed for the other one, whose pipelines the
    /// next match would then build in play.
    #[test]
    fn a_rig_for_a_setting_the_player_has_left_falls() {
        let mut app = raising();
        app.world_mut().resource_mut::<WarmUp>().warmed.push(Keys {
            msaa: Msaa::Off,
            sun_casts: false,
        });
        let choose = |app: &mut App, msaa: Msaa| {
            let world = app.world_mut();
            let mut views = world.query_filtered::<&mut Msaa, With<PlayerView>>();
            *views.single_mut(world).unwrap() = msaa;
            raised(app)
        };
        assert_eq!(choose(&mut app, Msaa::Sample4), [Msaa::Sample4]);
        assert!(choose(&mut app, Msaa::Off).is_empty());
        assert_eq!(choose(&mut app, Msaa::Sample2), [Msaa::Sample2]);
        assert_eq!(choose(&mut app, Msaa::Sample4), [Msaa::Sample4]);
    }

    /// The specimens come into view a few a frame until none is left. The link relies on it: a rig
    /// raised in a match builds its pipelines on the thread that sends.
    #[test]
    fn specimens_come_into_view_a_few_a_frame() {
        let mut app = App::new();
        app.add_systems(Update, reveal);
        let all = AT_ONCE * 2 + 1;
        for _ in 0..all {
            app.world_mut().spawn(specimen());
        }
        let mut specimens = app
            .world_mut()
            .query_filtered::<&Visibility, With<Specimen>>();
        for expected in [AT_ONCE, AT_ONCE * 2, all] {
            app.update();
            let in_view = specimens
                .iter(app.world())
                .filter(|visibility| **visibility != Visibility::Hidden)
                .count();
            assert_eq!(in_view, expected);
        }
    }

    /// The log names a late pipeline's drawer by the nearest name above its mesh, each once.
    #[test]
    fn a_late_pipeline_is_laid_at_a_named_door() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let hull = world.spawn(Name::new("Hull")).id();
        let plates = [0, 1].map(|_| world.spawn((Mesh3d(Handle::default()), ChildOf(hull))).id());
        let stray = world.spawn(Mesh3d(Handle::default())).id();
        let named = world
            .run_system_once(move |names: Names| {
                [names.of(&[plates[0], stray, plates[1]]), names.of(&[])]
            })
            .unwrap();
        assert_eq!(named, ["Hull, an unnamed mesh", "no mesh"]);
    }
}
