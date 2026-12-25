//! The warm-up: every render pipeline a match draws with is built behind the loading screen.
//!
//! Bevy builds a pipeline the first time something is drawn with it. On macOS it does so on the
//! thread that asked (`create_pipeline_task`, bevy_render 0.20.1), so a pipeline first asked for in
//! a match is a freeze; elsewhere the thing that asked goes undrawn until the pipeline is built.
//!
//! - **The rig.** [`Rig`] stands under the map once what it draws has loaded. Every module that
//!   draws in a match observes `Add<Rig>` and puts its own specimens under it ([`group`], [`show`]),
//!   made by the functions that make the live ones; [`Glbs`] reads what they take from the view glbs.
//! - **The end** is seen, never timed: the rig falls once each specimen has its pipeline in some
//!   view, no pipeline is waiting, and nothing has moved for [`SETTLED_FRAMES`] ([`Quiet`]). Until
//!   the first one falls the net client is on its loading screen and holds no link and no seat
//!   ([`WarmUp::over`]). Time in a minimised window counts for nothing: Bevy draws no view then.
//! - **A pipeline that cannot be built** is a bug, so the game stops and names it: at once when Bevy
//!   gives it up, after [`STUCK_AFTER`] when it or a specimen waits for something that never comes.
//! - **A new rig** stands whenever the player's settings ask for pipelines none has drawn
//!   ([`Keys`]), in a match too: the picture's own meshes are rebuilt at that moment anyway.
//! - **A pipeline built after that** is one the specimens lack: the log names it once, with what
//!   draws it ([`read_mail`]).
//!
//! Mounted by the windowed roots. The server and a headless client draw nothing and have none of it.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use bevy::camera::NormalizedRenderTarget;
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

mod glbs;
pub(crate) use glbs::{Authored, Glbs};
#[cfg(test)]
pub(crate) use glbs::{Layout, layout};

/// Resolution: where the rig stands: under every surface that could show or be shadowed by a
/// specimen (the ground lies near y = 0), and inside the camera's 1000 m far plane.
const UNDER_THE_MAP: Vec3 = Vec3::new(0.0, -400.0, 0.0);
/// Resolution: the specimens' scale. The widest, a tile of ground, is centimetres across at it, so
/// from the player's camera none covers a pixel.
const SPECIMEN_SCALE: f32 = 1.0e-4;
/// Resolution: how many drawn frames in a row must find nothing moving before a rig falls. DERIVED:
/// a new material is asked for a pipeline within 3 frames of its spawn (extracted, prepared,
/// retried once where it binds another new asset) and a shadow view within one more; twice that.
const SETTLED_FRAMES: u32 = 8;
/// Resolution: how long a rig may stand with work left and nothing moving before the game stops.
/// ASSUMED longer than any one pipeline or texture takes on the slowest machine we support: it ends
/// a wait for something that never comes, and must never end a slow one.
const STUCK_AFTER: Duration = Duration::from_secs(60);
/// Resolution: the most one frame adds to that wait, so that a machine waking from sleep has not
/// used it up.
const LONGEST_FRAME: Duration = Duration::from_secs(1);

/// The settings a rig has been drawn at. Absent from an app that draws nothing.
#[derive(Resource, Default)]
pub(crate) struct WarmUp {
    warmed: Vec<Keys>,
}

impl WarmUp {
    /// Whether nothing is left to wait for: the first rig has fallen, or this app draws nothing.
    pub(crate) fn over(warm_up: Option<&Self>) -> bool {
        warm_up.is_none_or(|warm_up| !warm_up.warmed.is_empty())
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

/// The specimens' root. Its `Add` asks every module that draws in a match for its specimens.
#[derive(Component)]
#[require(Transform::from_translation(UNDER_THE_MAP), Visibility, FallsWithRig)]
pub(crate) struct Rig {
    keys: Keys,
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

/// A specimen in `group`: `mesh` in `material`, unculled, so every view and light its scope reaches
/// draws it.
pub(crate) fn show<M: Material>(
    commands: &mut Commands,
    group: Entity,
    mesh: &Handle<Mesh>,
    material: &Handle<M>,
) {
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::IDENTITY,
        NoFrustumCulling,
        ChildOf(group),
    ));
}

/// Mounts nothing where nothing is drawn: an app with no render world builds no pipeline.
pub(crate) fn plugin(app: &mut App) {
    if app.get_sub_app(RenderApp).is_none() {
        return;
    }
    let mailbox = Mailbox::default();
    app.init_resource::<WarmUp>()
        .init_resource::<Watch>()
        .init_resource::<PresentationLoads>()
        .insert_resource(mailbox.clone())
        .add_plugins(ExtractResourcePlugin::<Watch>::default())
        .add_systems(PreStartup, glbs::request)
        .add_systems(
            Update,
            (
                read_mail,
                raise
                    .run_if(crate::sky::settled)
                    .after(crate::settings::ApplySettings),
            )
                .chain(),
        )
        .add_systems(PostUpdate, watch);
    app.sub_app_mut(RenderApp)
        .insert_resource(mailbox)
        .add_systems(Render, look.in_set(RenderSystems::Cleanup));
}

/// Stand a rig for the player's settings, unless one stands for them or has fallen for them, once
/// everything its specimens are made of has loaded.
#[expect(
    clippy::too_many_arguments,
    reason = "everything a rig waits for: the loads, the view, the sun and what already stands"
)]
fn raise(
    warm_up: Res<WarmUp>,
    loads: Res<PresentationLoads>,
    chains: Option<Res<GeometryLodChains>>,
    server: Res<AssetServer>,
    views: Query<&Msaa, With<PlayerView>>,
    lights: Query<(&DirectionalLight, &LightProfile)>,
    standing: Query<(Entity, Option<&Rig>), With<FallsWithRig>>,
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
    if warm_up.covers(keys) || standing.iter().any(stands) {
        return;
    }
    let loaded =
        |(path, asset): &(String, UntypedHandle)| required_loaded(&server, path, asset.id());
    if !loads.0.iter().all(loaded) || chains.is_none() {
        return;
    }
    fell(&standing, &mut commands);
    commands.spawn(Rig { keys });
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
    /// A rig and its specimens' meshes.
    Rig { rig: Entity, meshes: Vec<Entity> },
    /// Each new pipeline: the specimens lacked it.
    Late,
}

/// Point the render world at the rig that stands, or at late pipelines when none has to.
fn watch(
    warm_up: Res<WarmUp>,
    rigs: Query<Entity, With<Rig>>,
    children: Query<&Children>,
    drawn: Query<(), With<Mesh3d>>,
    mut watch: ResMut<Watch>,
) {
    let next = match rigs.iter().next() {
        Some(rig) => Watch::Rig {
            rig,
            meshes: children
                .iter_descendants(rig)
                .filter(|&specimen| drawn.contains(specimen))
                .collect(),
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
    cameras: Query<&ExtractedCamera>,
    mailbox: Res<Mailbox>,
    mut known: Local<usize>,
) {
    let asked = cache.pipelines().count();
    let new = std::mem::replace(&mut *known, asked);
    match &*watch {
        Watch::Idle => {}
        Watch::Rig { rig, meshes } => {
            let window = |camera: &ExtractedCamera| {
                matches!(camera.target, Some(NormalizedRenderTarget::Window(_)))
            };
            if !cameras.iter().any(window) {
                return; // Minimised: no view of the player's was drawn.
            }
            let has_pipeline = |mesh: MainEntity| {
                drawn.values().any(|view| view.contains_key(&mesh))
                    || shadows.values().any(|view| view.contains_key(&mesh))
            };
            let undrawn = meshes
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

    /// The main world's half over a rig the test's render world reports on: the client waits while
    /// anything is left, and the rig goes with everything that falls with it once nothing is.
    #[test]
    fn the_warm_up_is_over_when_its_rig_falls() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<WarmUp>()
            .init_resource::<Mailbox>()
            .add_systems(Update, read_mail);
        let keys = Keys {
            msaa: Msaa::default(),
            sun_casts: true,
        };
        let rig = app.world_mut().spawn(Rig { keys }).id();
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
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<WarmUp>()
            .init_resource::<Mailbox>()
            .add_systems(Update, read_mail);
        let keys = Keys {
            msaa: Msaa::default(),
            sun_casts: true,
        };
        let rig = app.world_mut().spawn(Rig { keys }).id();
        app.world().resource::<Mailbox>().open().seen = Some(Seen {
            broken: vec!["fixture pipeline".to_owned()],
            ..seen(rig, 0, 0, 5)
        });
        app.update();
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
