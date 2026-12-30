//! The game's damage-model view, game state only.
//!
//! The corner's stage: the struck tank's stage view dressed for the frame, and the record drawn
//! over it — the round's authored body, resolved by the record's round key, travelling the recorded
//! path nose first with a thin trail behind it, a ring where it crossed each plate or glanced off a
//! face, the record's fields (each spall cone, and a burst's) as one translucent volume in the
//! potency bands of their summed intensity, bounded where their directions stopped
//! ([`fields::volume`], and by the plane in the slice).
//! The shell rests where the record ends; a round the record has leave the tank runs on past the
//! path's last node along its last leg for the rest of the play ([`shell_share`]). A round that
//! bursts breaks up at the burst's record time: only a ring's nose piece flies on, the model
//! shortened to its share, and a few pieces of the round ride the burst field's front, each along
//! one of its directions to that direction's end ([`Piece`]). The nose and every field's front
//! move on the record's own clock at one constant slowdown ([`timeline::REPLAY_SLOWDOWN`]): the
//! nose along the record's timed path, a spall cone's front at the round's exit speed, a burst's
//! at its sideways speed ([`super::plan::Cone::speed`]), each from its record time. [`pace`] is a
//! record's corner times in a frame. The rule, the burst's beat and the frames' minimum lengths:
//! `demo/ux-spec.md` §3, "Time".
//! Rebuilt when the corner's record or frame changes; animated every frame from the corner's clock
//! alone, so a scrub lands on the same picture.
//!
//! Frames: a ricochet shows the tank as built, from outside. Every other shows it as its damage
//! model, as the x-ray and the garage do (`crate::tank_viewer`): the armour glass, each component as
//! it stands at the moment, from its state before the shot to its state after it as the picture
//! reaches it ([`standing`]). In the plate slice the armour is cut by a vertical plane through the
//! chord ([`Cut`]). A damaged frame is no outside view: what the shot reduced lies behind the plate.
//!
//! [`spawn_record`] draws a record over a tank that another draws: under an entity whose frame is
//! the record's, tagged for its owner. [`Playing`] plays it from a clock: the corner's here
//! ([`animate`]), the x-ray's in the game.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock};

use bevy::camera::ScalingMode;
use bevy::camera::{CameraOutputMode, Hdr, RenderTarget};
use bevy::ecs::system::SystemParam;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation, BlendState};
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};
use serde::Deserialize;

use super::fields::{self, FieldPrint, FieldsMaterial};
use super::material::GlowMaterial;
use super::picture::{PictureDetail, PictureJobs, Pictures, ViewPictures};
use super::plan::{BoxPlan, BurstPlan, Plan, Reach};
use super::timeline::{self, CornerKind};
use super::view::StageView;
use super::{Corner, CornerRig, Exhibits, Knobs};
use crate::checked::{Finite, Positive};
use crate::damage_cam::Stance;
use crate::damage_cam::shapes::TankShapes;
use crate::kind::Kind;
use crate::provenance::{Sourced, from_shipped_str};
use crate::render_policy::{CameraProfile, LightProfile, VisualScope};
use crate::rounds::BodyModel;
use crate::scene_depth::MainPassDepth;
use crate::spec::VolumeSpec;
use crate::tank_viewer::{CutHull, CutPlane, DrawnAsMet, Standing, fields_keep};

/// The corner's clear colour.
const BACKGROUND: Color = Color::srgb_u8(0x0F, 0x13, 0x18);
/// The trail's colour.
const LINE: Color = Color::srgb_u8(0xFF, 0xF4, 0xE0);
/// The trail's emission at full capability, for the bloom. TUNED.
const LINE_GLOW: f32 = 1.8;
/// The trail's width in calibres: a diagram choice, thin beside the shell it follows. TUNED.
const TRAIL_CALIBRES: f32 = 0.3;
/// A piece of a burst: a shard's length along its direction and its width, in calibres. TUNED: a
/// diagram choice, small beside the shell.
const PIECE_CALIBRES: (f32, f32) = (0.5, 0.2);
/// The most pieces a burst throws: an even subset of its field's directions. TUNED.
const PIECES_MAX: usize = 32;
/// A piece shrinks away over this many corner seconds from the moment it stops. TUNED.
const PIECE_FADE_S: f32 = 0.5;
/// The slice's and the ricochet's framed radius is at most this many calibres (TUNED), about the
/// stop or else the contact: 7.0 m for 88 mm, 0.63 m for a 7.9 mm round (DERIVED).
const FRAME_CALIBRES: f32 = 80.0;
/// A ring at a crossing: a calibre across, this thick (fraction of its radius). TUNED, as is its
/// glow.
const RING_THICKNESS: f32 = 0.12;
const RING_GLOW: f32 = 2.0;
/// The corner camera's vertical field (deg) in perspective.
const CORNER_FOV_DEG: f32 = 30.0;
/// The outside view frames this much of each leg either side of the contact (m). This and every
/// other framing length below is taken through [`Plan::reach`], so a small calibre frames tighter.
/// TUNED, as are the slice's figures below.
const LEG_FRAME_M: f32 = 1.5;
/// The Pen and Damaged frames look along the shot turned this far (deg) off it. TUNED.
const SHOT_NUDGE_DEG: f32 = 20.0;
/// Those frames hold the tank's bounds this much inside the field: the bounds scaled about their
/// centre by this factor just fit. TUNED.
const BOUNDS_MARGIN: f32 = 1.1;
/// The box fit of those frames checks the orbit at this many spins over a full turn, every 5°.
/// TUNED.
const ORBIT_SAMPLES: u32 = 72;
/// The box fit's bisection steps: DERIVED, they narrow the distance to 2⁻¹⁶ of the sphere's,
/// 0.3 mm of a 20 m sphere distance.
const FIT_STEPS: u32 = 16;
/// A direction whose cross product with the vertical is shorter than this (the sine of 0.06°) is
/// vertical, for choosing an axis or an up.
const VERTICAL_SIN: f32 = 1.0e-3;
/// A slice cut along a shot within this angle (deg) of vertical spans no vertical plane, and is
/// cut through the shot and the struck face's normal instead.
const SLICE_VERTICAL_FALLBACK_DEG: f32 = 10.0;
/// The slice frames this far (m) before the first crossing and past the stop (that shortened by
/// 0.6), and at least this tall across the shot.
const SLICE_LEAD_M: f32 = 1.0;
const SLICE_MIN_HEIGHT_M: f32 = 1.0;

#[derive(Component)]
pub struct StageCamera;

/// The round: one shell model, placed and scaled for the record on show.
#[derive(Component)]
pub(super) struct StageShell;

/// A piece of the round's burst, riding direction `ray` of the burst's field, cone `cone`. It is
/// never drawn where `cut`, the slice's plane, takes the field away.
#[derive(Component)]
pub(super) struct Piece {
    cone: usize,
    ray: usize,
    cut: Option<CutPlane>,
}

/// Everything [`rebuild`] spawns for one record.
#[derive(Component, Clone, Copy)]
pub(super) struct StageItem;

/// One leg of the trail between arc lengths `from` and `to`; `to` is unbounded on the last leg of a
/// round that left, which runs on behind the shell past the path's last node.
#[derive(Component)]
pub(super) struct LineSeg {
    from: f32,
    to: f32,
    brightness: f32,
}

/// A mark that appears when the shell's nose reaches an arc length of the line.
#[derive(Component)]
pub(super) struct MarkItem {
    at_arc: f32,
}

/// The record's fields' one volume, on the box about their reach ([`fields::bounds`]).
#[derive(Component)]
pub(super) struct FieldVolume;

/// What a slice takes of the struck tank: its armour and running gear cut by the plane, and the
/// components and shells that stand before it, by name. Nothing else is cut open.
#[derive(Clone)]
pub struct Cut {
    plane: CutPlane,
    hull: Arc<CutHull>,
    away: HashSet<String>,
}

impl Cut {
    /// Begin to cut the tank of `kind` that a hit under `plan` met standing so, its components and
    /// shells `shapes`. The hit took HP from none of them: the verdict of one that did is no slice's.
    pub(super) fn begin(kind: &Kind, plan: &Plan, stance: &Stance, shapes: &TankShapes) -> Self {
        let plane = slice_plane(plan);
        let away = (shapes.iter())
            .filter(|(_, shape)| plane.takes(shape.center()))
            .map(|(name, _)| name.to_owned());
        Self {
            plane,
            hull: CutHull::begin(kind.share(), stance.clone(), plane),
            away: away.collect(),
        }
    }
}

/// What the stage is built for; a change rebuilds it.
#[derive(Clone, PartialEq)]
pub(super) struct StageKey {
    turn: usize,
    record: usize,
    kind: CornerKind,
}

/// The built stage's shared state.
#[derive(Resource, Default)]
pub struct Stage {
    key: Option<StageKey>,
    /// Whether the built stage predates a change it depends on: another stage view, or another
    /// round's material.
    stale: bool,
    /// The hull the built stage is drawn under: its frame is the record's, its up the tank's.
    hull: Option<Entity>,
    /// The round's own material, which a burst's pieces wear ([`shell_material`]).
    round_material: Handle<StandardMaterial>,
    /// The game's damage-model view: preloaded scenes/materials by authored model identity, and
    /// the model currently instanced on the stage. A record without a body keeps it hidden.
    round_models: HashMap<&'static str, (Handle<WorldAsset>, Handle<StandardMaterial>)>,
    round_model: Option<&'static str>,
    /// The built record's depth pictures as the stage draws them ([`Plan::show`]), which its
    /// volume reads; held while the stage shows the record.
    pictures: ViewPictures,
    /// The along-shot frames' eye distance ([`shot_distance`]), one solve per record, never per
    /// frame: [`animate`] solves it before it frames and re-solves only when the record differs.
    /// `None` (a stage [`animate`] never ran on, as the tests' `Stage::default()`) makes [`framing`] solve on the
    /// spot; [`animate`]'s path always stores a fit first, so it never does.
    shot_fit: Option<ShotFit>,
    /// The shot fit's solves through [`Stage::fit_shot`].
    #[cfg(test)]
    shot_solves: usize,
}

/// A solved along-shot distance and what it was solved for.
#[derive(Clone, Copy, PartialEq)]
struct ShotFit {
    /// The record's turn and index.
    record: (usize, usize),
    distance: f32,
}

impl Stage {
    /// Rebuild at the next [`rebuild`].
    pub(super) fn invalidate(&mut self) {
        self.stale = true;
    }

    /// Store the along-shot distance for `plan` (the record `turn`, `record`), solving only
    /// when the stored fit is for another record.
    fn fit_shot(&mut self, turn: usize, record: usize, plan: &Plan) {
        let record = (turn, record);
        if self.shot_fit.is_some_and(|fit| fit.record == record) {
            return;
        }
        #[cfg(test)]
        {
            self.shot_solves += 1;
        }
        self.shot_fit = Some(ShotFit {
            record,
            distance: shot_distance(plan),
        });
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Stage>();
}

/// What lights the stage: `assets/ui/pen_cam.ron`, whose text says how.
static STAGE_LIGHT: LazyLock<StageLight> = LazyLock::new(|| {
    let text = include_str!("../../../assets/ui/pen_cam.ron");
    from_shipped_str("assets/ui/pen_cam.ron", text).unwrap_or_else(|error| panic!("{error}"))
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StageLight {
    fill_cd_m2: Sourced<Positive>,
    lamps: Vec<Lamp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lamp {
    lux: Sourced<Positive>,
    elevation_deg: Sourced<Finite>,
    azimuth_deg: Sourced<Finite>,
}

/// Leave the corner's image as opaque as it was cleared: the interface lays it by its alpha, in which
/// the damage model's glass keeps a tally of its own (`tank_viewer::Glass`).
const OPAQUE: BlendState = BlendState {
    color: BlendComponent::REPLACE,
    alpha: BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    },
};

/// A camera drawing the stage as the corner shows it, through `lens`, into a placeholder image: the
/// corner's or the warm-up's.
pub(super) fn inset_camera(
    images: &mut Assets<Image>,
    is_active: bool,
    lens: Projection,
) -> impl Bundle + use<> {
    let placeholder = super::hud::corner_image(images, UVec2::new(16, 10));
    (
        Camera3d::default(),
        Camera {
            order: -1,
            is_active,
            clear_color: ClearColorConfig::Custom(BACKGROUND),
            output_mode: CameraOutputMode::Write {
                blend_state: Some(OPAQUE),
                clear_color: ClearColorConfig::Custom(Color::BLACK),
            },
            ..default()
        },
        RenderTarget::Image(placeholder.into()),
        Hdr,
        MainPassDepth,
        Bloom::NATURAL,
        lens,
        CameraProfile::PenCamInset,
        AmbientLight {
            brightness: STAGE_LIGHT.fill_cd_m2.0.0,
            ..default()
        },
        crate::render_scale::NativeResolution,
    )
}

/// The inset camera, inactive, into a placeholder image until the corner's layout sizes one; the
/// stage's lamps, for that camera alone (in the kill cam's lesson the round stands in the
/// battlefield's light); the shell, hidden.
pub fn spawn_inset(commands: &mut Commands, images: &mut Assets<Image>) {
    let lens = Projection::Perspective(PerspectiveProjection {
        fov: CORNER_FOV_DEG.to_radians(),
        ..default()
    });
    commands.spawn((
        inset_camera(images, false, lens),
        Transform::from_xyz(6.0, 4.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        StageCamera,
        CornerRig,
    ));
    for lamp in &STAGE_LIGHT.lamps {
        let toward = crate::sky::toward_light(lamp.elevation_deg.0.0, lamp.azimuth_deg.0.0);
        commands.spawn((
            DirectionalLight {
                illuminance: lamp.lux.0.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(toward).looking_at(Vec3::ZERO, Vec3::Y),
            LightProfile::PenCamKey,
            CornerRig,
        ));
    }
    commands.spawn((
        Transform::IDENTITY,
        Visibility::Hidden,
        VisualScope::PEN_CAM_STAGE,
        StageShell,
        CornerRig,
    ));
}

/// The game's damage-model view: instance the body's authored scene when the record changes.
/// The record's round key is already on the wire; model dimensions are asset metadata, never
/// reconstructed from calibre. Bevy's changed-root spawner replaces the previous world instance.
/// Standalone stage fixtures mount rebuild/animation directly and supply their own model meshes.
pub(super) fn prepare_round(
    corner: Res<Corner>,
    exhibits: Res<Exhibits>,
    mut stage: ResMut<Stage>,
    asset_server: Res<AssetServer>,
    roots: Query<Entity, With<StageShell>>,
    mut commands: Commands,
) {
    let Some(showing) = corner.showing else {
        return;
    }; // No record on show.
    let Some(exhibit) = exhibits.0.get(showing.record) else {
        return;
    }; // Its library was withdrawn.
    let Some(model) = exhibit.plan.body else {
        return;
    }; // This round authors no drawn body.
    if stage.round_model == Some(model.scene) {
        return;
    }
    if roots.is_empty() {
        return;
    } // The inset has not been constructed yet.
    let root = roots
        .single()
        .expect("the game's damage-model inset has exactly one round root");
    let (scene, material) = stage
        .round_models
        .entry(model.scene)
        .or_insert_with(|| {
            (
                asset_server.load(GltfAssetLabel::Scene(0).from_asset(model.scene)),
                shell_material(&asset_server, model),
            )
        })
        .clone();
    commands.entity(root).insert(WorldAssetRoot(scene));
    stage.round_material = material;
    stage.round_model = Some(model.scene);
    stage.invalidate();
}

/// The material the shell model wears: bevy_pbr's glTF handler adds each glTF material's
/// `StandardMaterial` under `<label>/std` and gives a mesh of that material that handle
/// (`bevy_pbr-0.20.1/src/gltf.rs`, `on_material`); the model has one material, unscaled (MEASURED).
pub(super) fn shell_material(
    asset_server: &AssetServer,
    model: &BodyModel,
) -> Handle<StandardMaterial> {
    let label = GltfAssetLabel::Material {
        index: 0,
        is_scale_inverted: false,
    };
    asset_server.load(format!("{}#{label}/std", model.scene))
}

/// The round on the stage as [`animate`] places it: the shell model and a burst's pieces.
#[derive(SystemParam)]
pub struct StageRoundPose<'w, 's> {
    shell: Query<
        'w,
        's,
        (&'static mut Transform, &'static mut Visibility),
        (
            With<StageShell>,
            Without<LineSeg>,
            Without<MarkItem>,
            Without<FieldVolume>,
            Without<StageCamera>,
        ),
    >,
    pieces: Query<
        'w,
        's,
        (
            &'static Piece,
            &'static mut Transform,
            &'static mut Visibility,
        ),
        (
            With<StageItem>,
            Without<StageShell>,
            Without<LineSeg>,
            Without<MarkItem>,
            Without<FieldVolume>,
            Without<StageCamera>,
        ),
    >,
}

/// Rebuild the stage when the corner's record or frame changes.
#[expect(
    clippy::too_many_arguments,
    reason = "rebuilds the stage from the corner, the exhibits and the view into the mesh store and two material stores"
)]
pub fn rebuild(
    mut commands: Commands,
    corner: Res<Corner>,
    exhibits: Res<Exhibits>,
    mut stage: ResMut<Stage>,
    items: Query<Entity, With<StageItem>>,
    view: Res<StageView>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut glows: ResMut<Assets<GlowMaterial>>,
    mut volumes: ResMut<Assets<FieldsMaterial>>,
) {
    let key = corner.showing.map(|showing| StageKey {
        turn: showing.turn,
        record: showing.record,
        kind: showing.kind,
    });
    if key == stage.key && !stage.stale {
        return;
    }
    let Some(hull) = view.hull else {
        return; // The tank's stage view has not landed.
    };
    // Another record's showing withdraws the stage's ask of the pictures of the one before.
    let record = |key: &Option<StageKey>| key.as_ref().map(|key| (key.turn, key.record));
    if record(&stage.key) != record(&key) {
        stage.pictures = ViewPictures::default();
    }
    stage.key = key.clone();
    stage.stale = false;
    stage.hull = Some(hull);
    for entity in &items {
        commands.entity(entity).despawn();
    }
    // The damage model of the turn before, which may be cut otherwise; `animate` puts this one's.
    commands.entity(view.root).remove::<DrawnAsMet>();
    let Some(key) = key else {
        return; // No record on show.
    };
    let Some(exhibit) = exhibits.0.get(key.record) else {
        return; // The record on show has left the exhibits.
    };
    let as_built = if shows_inside(key.kind) {
        VisualScope::DORMANT_PROXY
    } else {
        VisualScope::PEN_CAM_STAGE
    };
    commands.entity(view.root).insert(as_built);
    spawn_record(
        &mut commands,
        &mut meshes,
        &mut glows,
        &mut volumes,
        &exhibit.plan,
        key.kind,
        hull,
        exhibit.cut_in(key.kind).map(|cut| cut.plane),
        &stage.round_material,
        (StageItem, VisualScope::PEN_CAM_STAGE),
    );
}

/// Whether frame `kind` shows the struck tank as its damage model, and not as it is built.
fn shows_inside(kind: CornerKind) -> bool {
    kind != CornerKind::Ricochet
}

/// How component `b` stands once `rise` of its fill has run: 0 before the picture reaches it, exactly
/// 1 once [`timeline::BOX_FILL_S`] has passed since. A component this shot took HP from rises from its state before the shot
/// (untouched, or red to [`BoxPlan::pool_lost_before`]) to its state after it
/// ([`BoxPlan::pool_lost`]); one whose HP pool the shot emptied rises red to the top and is out
/// of action once the rise completes. One the shot took no HP from holds its state throughout:
/// out of action from the start when lost before the shot.
pub fn standing(b: &BoxPlan, rise: f32) -> Standing {
    let after = Standing::of(b.lost, b.pool_lost());
    if !b.struck() || rise >= 1.0 {
        return after;
    }
    let before = b.pool_lost_before();
    let share = before + (b.pool_lost() - before) * rise;
    if share > 0.0 {
        Standing::Reduced(share)
    } else {
        Standing::Whole
    }
}

/// Every component of the struck tank, of `kind`, as it stands at the moment, and each shell that
/// the record names, but for what `cut` takes away. A shooter's record names only what the
/// shot reduced: the rest stands whole, so no earlier damage reaches the shooter.
fn standings(kind: &Kind, cut: Option<&Cut>, playing: &Playing) -> HashMap<String, Standing> {
    let volumes = kind.sheet().volumes.iter();
    let components = volumes.filter(|(_, volume)| matches!(volume, VolumeSpec::Component(_)));
    let mut standings: HashMap<_, _> = components
        .map(|(name, _)| (name.clone(), Standing::Whole))
        .collect();
    standings.extend(playing.standings());
    if let Some(cut) = cut {
        standings.retain(|name, _| !cut.away.contains(name));
    }
    standings
}

/// The box frame `kind` draws `plan`'s fields on ([`fields::bounds`]): every frame's but the
/// ricochet's, where the record threw any and its struck tank has a potency ([`Plan::potency`]:
/// with no crew station its bands would promise nothing). The volume is spawned and the pictures
/// shown under the one condition.
pub(super) fn field_box(plan: &Plan, kind: CornerKind) -> Option<(Vec3, Vec3)> {
    fields::bounds(&plan.cones).filter(|_| kind != CornerKind::Ricochet && plan.potency.is_some())
}

/// Draw `plan`'s record in frame `kind`: the trail, the rings, the fields and a burst's pieces,
/// under `hull`, an entity whose frame is the record's (the struck hull's). `cut` is the slice's
/// plane, which takes the fields and the pieces with the tank. The pieces
/// wear `round_material`, the round's own ([`shell_material`]). Everything spawned carries `tag`,
/// its owner's marker and the channel it draws on, and is hidden until [`Playing`] places it; the
/// volume reads the record's depth pictures as the view draws them, set each frame
/// ([`Playing::drawing`]).
#[expect(
    clippy::too_many_arguments,
    reason = "draws one plan: the spawn sinks, the plan and its frame, the parent and the cut, the round's material and the owner's tag are separate inputs"
)]
pub(super) fn spawn_record(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    glows: &mut Assets<GlowMaterial>,
    volumes: &mut Assets<FieldsMaterial>,
    plan: &Plan,
    kind: CornerKind,
    hull: Entity,
    cut: Option<CutPlane>,
    round_material: &Handle<StandardMaterial>,
    tag: impl Bundle + Clone,
) {
    // The trail, one cylinder per leg of the path from the drawn span's start; a round that left
    // trails on past the span behind the shell, and its last leg past the path's last node.
    let cylinder = meshes.add(Cylinder::new(0.5, 1.0));
    let line = &plan.line;
    for i in 1..line.points.len() {
        let (from, to) = (line.arc[i - 1].max(plan.start_arc), line.arc[i]);
        if to <= from {
            continue;
        }
        // In the slice the trail lies in the cut, so it is dimmed for the band to read through it.
        let brightness = plan.brightness_at(0.5 * (from + to))
            * if kind == CornerKind::Slice { 0.45 } else { 1.0 };
        let to = if plan.left() && i + 1 == line.points.len() {
            f32::INFINITY
        } else {
            to
        };
        let mut material = GlowMaterial::additive(LINE.into(), LINE_GLOW * brightness);
        material.set_fade(0.0);
        commands.spawn((
            Mesh3d(cylinder.clone()),
            MeshMaterial3d(glows.add(material)),
            Transform::IDENTITY,
            Visibility::Hidden,
            LineSeg {
                from,
                to,
                brightness,
            },
            tag.clone(),
            ChildOf(hull),
        ));
    }

    // Rings where the round crossed each plate, and the gouge of a bounce. The stop is the shell's
    // nose, so it gets no ring.
    let ring = meshes.add(Torus::new(1.0 - RING_THICKNESS, 1.0 + RING_THICKNESS));
    let mut mark = |commands: &mut Commands, transform: Transform, at_arc, glow: f32| {
        let mut material = GlowMaterial::additive(LINE.into(), glow);
        material.set_fade(0.0);
        commands.spawn((
            Mesh3d(ring.clone()),
            MeshMaterial3d(glows.add(material)),
            transform,
            Visibility::Hidden,
            MarkItem { at_arc },
            tag.clone(),
            ChildOf(hull),
        ));
    };
    let radius = plan.calibre * 0.5;
    if matches!(kind, CornerKind::Glass | CornerKind::Damaged) {
        for crossing in &plan.crossings {
            let travel = line.direction_at(crossing.entry_arc + 1e-3);
            let first = (crossing.entry_arc - plan.contact_arc).abs() < 1e-3;
            let transform = if first {
                ring_on_face(crossing.entry, plan.impact_normal, travel, radius)
            } else {
                ring_across(crossing.entry, travel, radius)
            };
            mark(commands, transform, crossing.entry_arc, RING_GLOW);
            if let Some(exit) = crossing.exit {
                let exit_arc = line.arc_of(exit);
                mark(
                    commands,
                    ring_across(exit, travel, radius),
                    exit_arc,
                    RING_GLOW,
                );
            }
        }
    }
    // The Ricochet frame's eye turns about the struck face's normal, square to the plane of both
    // legs ([`framing`]); a bounce leaves in its plane of incidence, which holds that normal, so
    // the eye lies in the face's plane and a gouge on the face would read as a flat bar at the apex.
    for bounce in plan.bounces.iter().filter(|_| kind != CornerKind::Ricochet) {
        mark(
            commands,
            ring_on_face(bounce.point, bounce.normal, bounce.incoming, radius),
            bounce.arc,
            RING_GLOW,
        );
    }

    // The fields: one volume on the box about their reach.
    if let (Some((lo, hi)), Some(potency)) = (field_box(plan, kind), &plan.potency) {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_corners(lo, hi))),
            MeshMaterial3d(volumes.add(fields::volume(potency, cut))),
            Transform::from_translation(0.5 * (lo + hi)),
            Visibility::Hidden,
            FieldVolume,
            tag.clone(),
            ChildOf(hull),
        ));
    }

    // A burst's pieces: one mesh and the round's material shared by all, no light.
    if let Some(index) = plan.burst.as_ref().and_then(|burst| burst.cone)
        && plan.body.is_some()
        && kind != CornerKind::Ricochet
    {
        let shard = meshes.add(Tetrahedron::default());
        for ray in piece_rays(plan.cones[index].rays.len()) {
            commands.spawn((
                Mesh3d(shard.clone()),
                MeshMaterial3d(round_material.clone()),
                Transform::IDENTITY,
                Visibility::Hidden,
                Piece {
                    cone: index,
                    ray,
                    cut,
                },
                tag.clone(),
                ChildOf(hull),
            ));
        }
    }
}

/// The ring a calibre across on a face, stretched along the line's track on it by
/// `1 / cos(incidence)`.
fn ring_on_face(point: Vec3, normal: Vec3, travel: Vec3, radius: f32) -> Transform {
    let normal = normal.normalize_or(Vec3::Y);
    let along = (travel - normal * travel.dot(normal))
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    let cos = (-travel).dot(normal).abs().max(0.2);
    let across = along.cross(normal);
    Transform::from_translation(point + normal * 0.003)
        .with_rotation(Quat::from_mat3(&Mat3::from_cols(along, normal, across)))
        .with_scale(Vec3::new(radius / cos, radius, radius))
}

/// A ring a calibre across, square to the line.
fn ring_across(point: Vec3, travel: Vec3, radius: f32) -> Transform {
    Transform::from_translation(point)
        .with_rotation(Quat::from_rotation_arc(
            Vec3::Y,
            travel.normalize_or(Vec3::Y),
        ))
        .with_scale(Vec3::splat(radius))
}

/// The slice plane: vertical through the stopping chord, its normal horizontal and toward the
/// side from which the round travels left to right. A near-vertical chord is cut through the
/// chord and the struck face's normal instead.
fn slice_plane(plan: &Plan) -> CutPlane {
    let d = plan.chord_direction();
    let point = plan.stop.unwrap_or(plan.impact_point);
    let vertical = d.y.abs() > SLICE_VERTICAL_FALLBACK_DEG.to_radians().cos();
    let mut normal = if vertical {
        d.cross(plan.impact_normal)
            .try_normalize()
            .unwrap_or_else(|| d.any_orthonormal_vector())
    } else {
        d.cross(Vec3::Y).normalize()
    };
    // Looking along −normal with +Y up puts `(−normal) × up` on the right.
    if (-normal).cross(Vec3::Y).dot(d) < 0.0 {
        normal = -normal;
    }
    CutPlane {
        out: normal,
        at: normal.dot(point),
    }
}

/// The corner time at which the record reaches record time `t` (s): the nose stands at the drawn
/// span's start once the frame has opened, and the record runs on from there at
/// [`timeline::REPLAY_SLOWDOWN`]. Every frame plays the one clock.
fn corner_at(plan: &Plan, t: f32) -> f32 {
    timeline::OPEN_S + (t - plan.line.time_at(plan.start_arc)) * timeline::REPLAY_SLOWDOWN
}

/// The arc length of the shell's nose at corner time `c`: the record's own arc at the record time
/// `c` stands for ([`corner_at`]), so it crosses each leg at that leg's record speed scaled and
/// stops where the record's path ends; a round that left runs on past the path's last node along
/// its last leg at that leg's speed ([`super::plan::Polyline::arc_at_time`]). Reduce motion puts it
/// at the span's end once the frame has opened.
fn head_arc(plan: &Plan, c: f32, reduce: bool) -> f32 {
    let from = timeline::OPEN_S;
    if reduce {
        return if c >= from {
            plan.end_arc
        } else {
            plan.start_arc
        };
    }
    let t = plan.line.time_at(plan.start_arc) + (c - from).max(0.0) / timeline::REPLAY_SLOWDOWN;
    let head = plan.line.arc_at_time(t).max(plan.start_arc);
    if plan.left() {
        head
    } else {
        head.min(plan.line.length())
    }
}

/// The corner time at which the nose reaches arc `s`.
fn time_at_arc(plan: &Plan, s: f32, reduce: bool) -> f32 {
    if reduce {
        return timeline::OPEN_S;
    }
    corner_at(plan, plan.line.time_at(s.max(plan.start_arc)))
}

/// The corner time at which cone `index` is thrown: its record time.
fn cone_start(plan: &Plan, index: usize, reduce: bool) -> f32 {
    if reduce {
        return timeline::OPEN_S;
    }
    corner_at(plan, plan.cones[index].t)
}

/// How far (m) cone `index`'s front has run from its origin at corner time `c`, negative before the
/// cone is thrown: its own speed ([`super::plan::Cone::speed`]) over the record time since it was
/// thrown, so on screen it runs at that speed over [`timeline::REPLAY_SLOWDOWN`], whatever the
/// line's length.
fn front_radius(plan: &Plan, index: usize, c: f32) -> f32 {
    let dt = (c - cone_start(plan, index, false)) / timeline::REPLAY_SLOWDOWN;
    plan.cones[index].front(dt)
}

/// The corner time at which component `b`'s fill starts, in every frame: the nose's entry, or the
/// moment the dosing cone's front has run the distance the plan gives at that front's own speed;
/// never for a component the picture does not reach.
fn box_start(plan: &Plan, b: &BoxPlan, reduce: bool) -> f32 {
    match b.reached_at {
        Some(Reach::Line(arc)) => time_at_arc(plan, arc, reduce),
        Some(Reach::Cone { cone, distance }) => {
            if reduce {
                cone_start(plan, cone, true)
            } else {
                cone_start(plan, cone, false)
                    + plan.cones[cone].run_time(distance) * timeline::REPLAY_SLOWDOWN
            }
        }
        None => f32::INFINITY,
    }
}

/// `plan`'s corner times in frame `kind`: its travel, its settle — everything [`arrived`] and, where
/// the frame draws fields, those thinned — and the hold and length that follow ([`timeline::Pace`]).
pub(super) fn pace(plan: &Plan, kind: CornerKind) -> timeline::Pace {
    let thinning = field_box(plan, kind).map_or(0.0, |_| timeline::FIELD_THIN_S);
    timeline::Pace::new(kind, travel_end(plan), arrived(plan) + thinning)
}

/// The corner time at which the nose reaches the drawn span's end. A plan with no line travels
/// nowhere.
fn travel_end(plan: &Plan) -> f32 {
    if plan.line.points.len() < 2 {
        timeline::OPEN_S
    } else {
        time_at_arc(plan, plan.end_arc, false)
    }
}

/// The corner time by which every element of `plan` has arrived: the nose at the drawn span's end,
/// each cone's front at its longest reach, a burst's break-up (with a field or without one) and
/// each of its pieces gone, and each dosed component's fill complete.
fn arrived(plan: &Plan) -> f32 {
    let cones = plan.cones.iter().enumerate().map(|(index, cone)| {
        cone_start(plan, index, false) + cone.run_time(cone.max_reach()) * timeline::REPLAY_SLOWDOWN
    });
    let pieces = plan
        .burst
        .iter()
        .filter_map(|burst| burst.cone)
        .flat_map(|index| {
            piece_rays(plan.cones[index].rays.len())
                .map(move |ray| piece_stop(plan, index, ray) + PIECE_FADE_S)
        });
    let boxes = plan
        .boxes
        .iter()
        .map(|b| box_start(plan, b, false) + timeline::BOX_FILL_S)
        .filter(|t| t.is_finite());
    let bursts = plan
        .burst
        .iter()
        .map(|burst| burst_start(plan, burst, false));
    cones
        .chain(pieces)
        .chain(bursts)
        .chain(boxes)
        .fold(travel_end(plan), f32::max)
}

/// The corner time at which `burst` breaks the shell up: its record time, or under reduce motion
/// the frame's opening, where every element shows whole.
fn burst_start(plan: &Plan, burst: &BurstPlan, reduce: bool) -> f32 {
    if reduce {
        timeline::OPEN_S
    } else {
        corner_at(plan, burst.t)
    }
}

/// The share of the shell model's length drawn at corner time `c`, `None` while none is: the
/// whole model from the frame's opening; from a burst on ([`burst_start`]) only the nose piece where
/// one flies on, at its share of the round ([`BurstPlan::nose`]), and nothing where none does (a
/// round that burst at rest). A round the record has leave the tank runs on past its
/// path's last node ([`head_arc`]) and no frame follows it, so nothing hides it in flight: its
/// bound is the play's end, the corner's or the lesson's (the x-ray's clock stops at the hold, and
/// the shell with it). Under reduce motion a round that left is never drawn, since it would stand
/// parked in the air at the span's end. A plan with no line ([`Plan::bare`]) draws no shell.
fn shell_share(plan: &Plan, c: f32, reduce: bool) -> Option<f32> {
    if plan.body.is_none()
        || c < timeline::OPEN_S
        || plan.line.points.len() < 2
        || (reduce && plan.left())
    {
        return None;
    }
    match &plan.burst {
        Some(burst) if c >= burst_start(plan, burst, reduce) => burst.nose,
        _ => Some(1.0),
    }
}

/// The game's damage-model view: the nose stays on the recorded path. The body follows its
/// trailing chord while leading travel and keeping its tail outside the recently struck planes
/// that still contain the nose. Several reflections can fit within one model length; changing
/// the latest plane must not release the tail through the preceding face at their shared apex.
fn shell_transform(plan: &Plan, head: f32, share: f32) -> Transform {
    let nose = plan.line.at(head);
    let length = share * shell_length(plan);
    let back = plan.line.at(head - length);
    let travel = plan.line.direction_at(head);
    let chord = (nose - back).try_normalize().unwrap_or(travel);
    let mut planes = Vec::new();
    if length > 0.0 {
        for bounce in plan
            .bounces
            .iter()
            .rev()
            .filter(|bounce| bounce.arc <= head)
        {
            let height = (nose - bounce.point).dot(bounce.normal);
            // The latest face remains the pose's constraint. Earlier faces within the body's
            // trailing span also constrain it while the nose is outside; a later crossing into
            // an earlier face is recorded travel, not an outside-halfspace claim.
            if planes.is_empty() || (head - bounce.arc <= length && height >= 0.0) {
                // DERIVED: tail = nose - length * body, hence body.dot(normal) <= height/length.
                planes.push((bounce.normal, (height / length).clamp(0.0, 1.0)));
            }
        }
    }
    let body = face_safe_body(chord, travel, &planes);
    Transform::from_translation(nose)
        .looking_to(body, Vec3::Y)
        .with_scale(Vec3::new(1.0, 1.0, share))
}

/// The game's damage-model view: a leading unit body axis subject to the tail's plane bounds,
/// `planes` latest face first. Three faces reached within one model length can leave no leading
/// axis outside them all (a corner tighter than the model); the earliest faces are then released
/// one by one, so the pose keeps the latest faces it can, and with none released travel itself
/// leads.
fn face_safe_body(chord: Vec3, travel: Vec3, planes: &[(Vec3, f32)]) -> Vec3 {
    (0..=planes.len())
        .rev()
        .find_map(|kept| leading_body(chord, travel, &planes[..kept]))
        .expect("travel itself is a leading candidate when no face bounds the pose")
}

/// The game's damage-model view: [`face_safe_body`] under every bound of `planes`, if any leading
/// axis meets them all. A sphere's closest axis to a desired direction is that direction, on one
/// bound's circle, or at two circles' intersection. Candidate sets for both chord and travel
/// provide a leading choice when the chord's own optimum points backwards; the leading candidate
/// nearest the chord wins. Parallel bounds need no pair candidate: their circles suffice.
fn leading_body(chord: Vec3, travel: Vec3, planes: &[(Vec3, f32)]) -> Option<Vec3> {
    // Resolution: covers dot/cross/normalization rounding in unit-vector constraints, below a
    // micrometre of tail displacement for the authored models; never widens the position guard.
    const AXIS_SLACK: f32 = 16.0 * f32::EPSILON;
    let mut candidates = vec![chord, travel];
    for (i, &(normal, limit)) in planes.iter().enumerate() {
        for desired in [chord, travel] {
            // A direction along the normal has no preferred point on this circle.
            if let Some(tangent) = (desired - normal * desired.dot(normal)).try_normalize() {
                candidates.push(normal * limit + tangent * (1.0 - limit * limit).max(0.0).sqrt());
            }
        }
        for &(other, bound) in &planes[..i] {
            let cross = normal.cross(other);
            let square = cross.length_squared();
            if square == 0.0 {
                continue; // Parallel circles have no isolated intersection.
            }
            let center = (other.cross(cross) * limit + cross.cross(normal) * bound) / square;
            let remaining = 1.0 - center.length_squared();
            if remaining >= 0.0 {
                let offset = cross * (remaining / square).sqrt();
                candidates.extend([center + offset, center - offset]);
            }
        }
    }
    candidates
        .into_iter()
        .map(|candidate| {
            candidate
                .try_normalize()
                .expect("a body-axis candidate on the unit sphere is finite and nonzero")
        })
        .filter(|axis| {
            axis.dot(travel) > 0.0
                && planes
                    .iter()
                    .all(|&(normal, limit)| axis.dot(normal) <= limit + AXIS_SLACK)
        })
        .max_by(|a, b| a.dot(chord).total_cmp(&b.dot(chord)))
}

/// The game's damage-model view: the authored body's length (m), zero without a drawn body.
fn shell_length(plan: &Plan) -> f32 {
    plan.body.map_or(0.0, |model| model.length_m)
}

/// Where the trail ends: its arc along the line and its point. Behind a drawn shell (`share` of
/// the model, [`shell_share`]) it ends at the model's tail, which within a model length past a
/// bend can stand off the line as its pose leads travel while clearing the struck face;
/// otherwise at the nose.
fn trail_end(plan: &Plan, head: f32, share: Option<f32>) -> (f32, Vec3) {
    let Some(share) = share else {
        return (head, plan.line.at(head));
    };
    let tail = shell_transform(plan, head, share).transform_point(
        Vec3::Z
            * plan
                .body
                .expect("a drawn shell has its authored model")
                .length_m,
    );
    (head - share * shell_length(plan), tail)
}

/// The directions of a field of `count` that a burst's pieces ride, by index: an even subset, at
/// most [`PIECES_MAX`].
fn piece_rays(count: usize) -> impl Iterator<Item = usize> {
    let pieces = count.min(PIECES_MAX);
    (0..pieces).map(move |k| k * count / pieces)
}

/// The corner time at which the piece on direction `ray` of cone `index` stops: its front reaches
/// the direction's drawn reach.
fn piece_stop(plan: &Plan, index: usize, ray: usize) -> f32 {
    let cone = &plan.cones[index];
    cone_start(plan, index, false) + cone.run_time(cone.rays[ray].reach) * timeline::REPLAY_SLOWDOWN
}

/// The drawn extent of the trail leg between arcs `from` and `to`, cut at the trail's end: the
/// leg holding that end runs to its point, so an unbounded `to` always ends there.
fn trail_span(plan: &Plan, from: f32, to: f32, end: (f32, Vec3)) -> Option<(Vec3, Vec3)> {
    let (end_arc, end_point) = end;
    if end_arc <= from {
        return None;
    }
    let b = if end_arc <= to {
        end_point
    } else {
        plan.line.at(to)
    };
    Some((plan.line.at(from), b))
}

/// Whether the inset camera draws `showing`: only a corner's; the kill cam's lesson draws the
/// stage on the world.
fn inset_active(showing: &super::Showing) -> bool {
    showing.surface == super::Surface::Corner
}

/// One record's elements as a frame plays them: `plan` at corner time `c`, under
/// reduce motion or not, with the shell's head and the trail's end derived once. The corner plays
/// its stage through it ([`animate`]) and the x-ray its record over the live tank; each hands
/// it its own elements, so one clock never reaches the other's.
pub(super) struct Playing<'a> {
    plan: &'a Plan,
    c: f32,
    reduce: bool,
    /// The record's depth pictures as the view draws them and their atlas ([`Self::drawing`]).
    pictures: Option<&'a (Arc<Pictures>, Handle<Image>)>,
    head: f32,
    share: Option<f32>,
    end: (f32, Vec3),
    line_fade: f32,
}

impl<'a> Playing<'a> {
    pub(super) fn new(plan: &'a Plan, c: f32, reduce: bool) -> Self {
        let head = head_arc(plan, c, reduce);
        let share = shell_share(plan, c, reduce);
        let end = trail_end(plan, head, share);
        let mut playing = Self {
            plan,
            c,
            reduce,
            pictures: None,
            head,
            share,
            end,
            line_fade: 1.0,
        };
        if reduce {
            playing.line_fade = playing.fade_from(timeline::OPEN_S);
        }
        playing
    }

    /// The frame drawing its fields from `pictures` ([`ViewPictures::drawn`]): the prints
    /// ([`Self::prints`]) and the atlas every field material reads are one layout. Without them it
    /// draws no field.
    pub(super) fn drawing(self, pictures: Option<&'a (Arc<Pictures>, Handle<Image>)>) -> Self {
        Self { pictures, ..self }
    }

    /// An element's fade-in from corner time `start`: short, longer under reduce motion.
    fn fade_from(&self, start: f32) -> f32 {
        let span = if self.reduce {
            timeline::REDUCED_FADE_S
        } else {
            0.12
        };
        timeline::progress(self.c, start, span)
    }

    /// The shell model's pose, nose at the head at the record's calibre and the share of it drawn,
    /// or `None` while it is not drawn; the trail ends at its tail.
    pub(super) fn shell(&self) -> Option<Transform> {
        self.share
            .map(|share| shell_transform(self.plan, self.head, share))
    }

    /// A piece of a burst: placed, or hidden while [`Self::piece_pose`] draws none.
    pub(super) fn piece(
        &self,
        piece: &Piece,
        transform: &mut Mut<Transform>,
        visibility: &mut Mut<Visibility>,
    ) {
        match self.piece_pose(piece) {
            Some(pose) => {
                transform.set_if_neq(pose);
                visibility.set_if_neq(Visibility::Inherited);
            }
            None => {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }

    /// A piece's pose in the record's frame, or `None` while it is not drawn: from its field's
    /// throw (the burst), on its direction from the field's origin at the field's front
    /// ([`front_radius`]), so the pieces are where the field's volume ends; stopped at the
    /// direction's drawn reach and shrunk away over [`PIECE_FADE_S`] from the moment it stops
    /// ([`piece_stop`]). A shard of [`PIECE_CALIBRES`] at the record's calibre, its length along
    /// the direction. Never under reduce motion, nor on the eye's side of the slice plane.
    fn piece_pose(&self, piece: &Piece) -> Option<Transform> {
        let (plan, c) = (self.plan, self.c);
        if self.reduce || c < cone_start(plan, piece.cone, false) {
            return None;
        }
        let cone = &plan.cones[piece.cone];
        let ray = &cone.rays[piece.ray];
        let at = cone.origin + ray.direction * front_radius(plan, piece.cone, c).min(ray.reach);
        if piece.cut.is_some_and(|cut| cut.takes(at)) {
            return None;
        }
        let gone = timeline::progress(c, piece_stop(plan, piece.cone, piece.ray), PIECE_FADE_S);
        if gone >= 1.0 {
            return None;
        }
        let size = 1.0 - timeline::ease_exit(gone);
        let (length, width) = PIECE_CALIBRES;
        Some(
            Transform::from_translation(at)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, ray.direction))
                .with_scale(Vec3::new(width, length, width) * plan.calibre * size),
        )
    }

    /// A trail leg: along its drawn extent, lit by its brightness, or hidden.
    pub(super) fn line(
        &self,
        seg: &LineSeg,
        material: &MeshMaterial3d<GlowMaterial>,
        transform: &mut Transform,
        visibility: &mut Mut<Visibility>,
        glows: &mut Assets<GlowMaterial>,
    ) {
        let plan = self.plan;
        let Some((a, b)) = trail_span(plan, seg.from, seg.to, self.end) else {
            visibility.set_if_neq(Visibility::Hidden);
            return;
        };
        let span = b - a;
        let length = span.length();
        if length < 1e-5 {
            visibility.set_if_neq(Visibility::Hidden);
            return;
        }
        let trail_width = plan.calibre * TRAIL_CALIBRES;
        *transform = Transform::from_translation(0.5 * (a + b))
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, span / length))
            .with_scale(Vec3::new(trail_width, length, trail_width));
        if let Some(mut m) = glows.get_mut(&material.0) {
            m.set_fade(self.line_fade);
            m.set_intensity(LINE_GLOW * seg.brightness);
        }
        visibility.set_if_neq(Visibility::Inherited);
    }

    /// A ring: faded in as the nose reaches its arc.
    pub(super) fn mark(
        &self,
        mark: &MarkItem,
        material: &MeshMaterial3d<GlowMaterial>,
        visibility: &mut Mut<Visibility>,
        glows: &mut Assets<GlowMaterial>,
    ) {
        let fade = self.fade_from(time_at_arc(self.plan, mark.at_arc, self.reduce));
        if let Some(mut m) = glows.get_mut(&material.0) {
            m.set_fade(fade);
        }
        visibility.set_if_neq(if fade > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }

    /// The fields' volume (the spall cones' and a burst's): the fields `prints` in world space under
    /// the record frame ([`Self::prints`]; hidden without them), each field's front run out from
    /// its origin, or under reduce motion each whole field faded in; thinned at the end
    /// ([`Self::fields_keep`]).
    pub(super) fn fields(
        &self,
        volume: &MeshMaterial3d<FieldsMaterial>,
        visibility: &mut Mut<Visibility>,
        prints: Option<&[FieldPrint]>,
        volumes: &mut Assets<FieldsMaterial>,
    ) {
        let (plan, c) = (self.plan, self.c);
        let fade = (0..plan.cones.len())
            .map(|index| {
                if self.reduce {
                    self.fade_from(cone_start(plan, index, true))
                } else if front_radius(plan, index, c) > 0.0 {
                    1.0
                } else {
                    0.0
                }
            })
            .fold(0.0, f32::max);
        let Some(prints) = prints.filter(|_| fade > 0.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            return;
        };
        if let Some(mut m) = volumes.get_mut(&volume.0) {
            m.pictures = self.pictures.map(|(_, atlas)| atlas.clone());
            if let Some(potency) = &plan.potency {
                m.set_fields(prints, potency);
            }
            m.set_fade(fade * self.fields_keep());
        }
        visibility.set_if_neq(Visibility::Inherited);
    }

    /// The share of their colour the fields keep: all of it until everything has [`arrived`], then
    /// thinned over [`timeline::FIELD_THIN_S`] to the hold's.
    fn fields_keep(&self) -> f32 {
        let thinned = timeline::progress(self.c, arrived(self.plan), timeline::FIELD_THIN_S);
        1.0_f32.lerp(fields_keep(), timeline::ease_standard(thinned))
    }

    /// Selected fields in world space under the record frame `hull`: its origin, its picture's frame,
    /// pitch and faces, its strength and law, and its front run out from the origin, or under
    /// reduce motion its longest reach once it is thrown and negative before.
    /// `None` without the pictures ([`Self::drawing`]).
    pub(super) fn prints(&self, hull: &GlobalTransform) -> Option<Vec<FieldPrint>> {
        let (plan, c) = (self.plan, self.c);
        let (pictures, _) = self.pictures?;
        let linear = hull.affine().matrix3;
        let unit = |v: Vec3| {
            let v = linear * v;
            v / v.length().max(1e-6)
        };
        let prints = pictures
            .indices
            .iter()
            .zip(&pictures.fields)
            .map(|(&index, picture)| {
                let cone = &plan.cones[index];
                let scale = (linear * picture.axis).length();
                let front = if self.reduce {
                    if c >= cone_start(plan, index, true) {
                        picture.longest
                    } else {
                        -1.0
                    }
                } else {
                    front_radius(plan, index, c)
                };
                FieldPrint {
                    origin: hull.transform_point(cone.origin),
                    axis: unit(picture.axis),
                    u: unit(picture.u),
                    v: unit(picture.v),
                    half_angle: picture.half_angle,
                    inner: picture.inner,
                    pitch: picture.pitch,
                    faces: picture.lanes(),
                    front: front * scale,
                    scale,
                    longest: picture.longest,
                    strength: cone.strength,
                    law: fields::law_lane(cone.field, cone.strata),
                }
            })
            .collect();
        Some(prints)
    }

    /// How far component `b`'s fill has risen from its state before the shot to its state after
    /// it: nothing until the picture reaches it, whole [`timeline::BOX_FILL_S`] later.
    pub(super) fn rise(&self, b: &BoxPlan) -> f32 {
        let start = box_start(self.plan, b, self.reduce);
        if self.reduce {
            return self.fade_from(start);
        }
        // From the very moment that [`pace`] settles at, where a clock may stop.
        if self.c >= start + timeline::BOX_FILL_S {
            return 1.0;
        }
        timeline::ease_enter(timeline::progress(self.c, start, timeline::BOX_FILL_S))
    }

    /// Every component the record names, by name, as it stands at the moment.
    pub(super) fn standings(&self) -> impl Iterator<Item = (String, Standing)> {
        (self.plan.boxes.iter()).map(|b| (b.name.clone(), standing(b, self.rise(b))))
    }
}

/// Animate the stage from the corner's clock and frame the corner camera.
#[expect(
    clippy::too_many_arguments,
    reason = "one query per disjoint stage element plus two material stores, the queries kept disjoint by their `Without` filters"
)]
pub fn animate(
    corner: Res<Corner>,
    knobs: Res<Knobs>,
    (exhibits, detail, mut images, mut jobs): (
        Res<Exhibits>,
        Res<PictureDetail>,
        ResMut<Assets<Image>>,
        ResMut<PictureJobs>,
    ),
    mut stage: ResMut<Stage>,
    (view, met, mut commands): (Res<StageView>, Query<&DrawnAsMet>, Commands),
    hulls: Query<&GlobalTransform>,
    mut glows: ResMut<Assets<GlowMaterial>>,
    mut fields: ResMut<Assets<FieldsMaterial>>,
    mut lines: Query<
        (
            &LineSeg,
            &MeshMaterial3d<GlowMaterial>,
            &mut Transform,
            &mut Visibility,
        ),
        (
            With<StageItem>,
            Without<MarkItem>,
            Without<FieldVolume>,
            Without<StageCamera>,
        ),
    >,
    mut marks: Query<
        (&MarkItem, &MeshMaterial3d<GlowMaterial>, &mut Visibility),
        (With<StageItem>, Without<LineSeg>, Without<FieldVolume>),
    >,
    mut volumes: Query<
        (&MeshMaterial3d<FieldsMaterial>, &mut Visibility),
        (
            With<StageItem>,
            With<FieldVolume>,
            Without<LineSeg>,
            Without<MarkItem>,
        ),
    >,
    mut camera: Query<
        (&mut Camera, &mut Transform, &mut Projection),
        (With<StageCamera>, Without<LineSeg>, Without<FieldVolume>),
    >,
    mut round: StageRoundPose,
) {
    let mounted = (
        super::pending_viewer(camera.single_mut()),
        super::pending_viewer(round.shell.single_mut()),
    );
    let (Some((mut camera, mut eye, mut projection)), Some((mut shell_pose, mut shell_visibility))) =
        mounted
    else {
        // Rig::teardown removes both roots and clears the corner; no stage is mounted then.
        assert!(
            mounted.0.is_none() && mounted.1.is_none() && corner.showing.is_none(),
            "the game's damage-model stage mounts its camera and round root together before showing a record"
        );
        return;
    };
    let Some(showing) = corner.showing else {
        camera.is_active = false;
        shell_visibility.set_if_neq(Visibility::Hidden);
        return; // No record on show.
    };
    let Some(exhibit) = exhibits.0.get(showing.record) else {
        camera.is_active = false;
        shell_visibility.set_if_neq(Visibility::Hidden);
        return; // The record on show has left the exhibits.
    };
    camera.is_active = inset_active(&showing);
    let plan = &*exhibit.plan;
    let kind = showing.kind;
    let c = showing.c;
    // The fields' pictures at the detail of the target the record is drawn into.
    let detail = match showing.surface {
        super::Surface::Corner => detail.corner,
        super::Surface::World => detail.world,
    };
    if field_box(plan, kind).is_some()
        && let Some(detail) = detail
    {
        plan.show(&mut stage.pictures, detail, &mut images, &mut jobs);
    }
    let drawn = stage.pictures.drawn().cloned();
    let playing = Playing::new(plan, c, knobs.reduce_motion).drawing(drawn.as_ref());

    match playing.shell() {
        Some(want) => {
            if *shell_pose != want {
                *shell_pose = want;
            }
            shell_visibility.set_if_neq(Visibility::Inherited);
        }
        None => {
            shell_visibility.set_if_neq(Visibility::Hidden);
        }
    }
    for (piece, mut transform, mut visibility) in &mut round.pieces {
        playing.piece(piece, &mut transform, &mut visibility);
    }
    for (seg, material, mut transform, mut visibility) in &mut lines {
        playing.line(seg, material, &mut transform, &mut visibility, &mut glows);
    }
    for (mark, material, mut visibility) in &mut marks {
        playing.mark(mark, material, &mut visibility, &mut glows);
    }
    // The fields are taken in the hull's frame, and drawn once their pictures are written.
    let hull = stage.hull.and_then(|hull| hulls.get(hull).ok());
    let prints = hull.and_then(|hull| playing.prints(hull));
    for (volume, mut visibility) in &mut volumes {
        playing.fields(volume, &mut visibility, prints.as_deref(), &mut fields);
    }
    if shows_inside(kind) {
        let cut = exhibit.cut_in(kind);
        let standings = standings(&view.kind, cut, &playing);
        if met.get(view.root).ok().map(|met| &met.standings) != Some(&standings) {
            commands.entity(view.root).insert(DrawnAsMet {
                standings,
                scope: VisualScope::PEN_CAM_STAGE,
                cut: cut.map(|cut| Arc::clone(&cut.hull)),
            });
        }
    }
    stage.fit_shot(showing.turn, showing.record, plan);
    let (want, want_projection) = framing(plan, kind, c, &knobs, &stage);
    if *eye != want {
        *eye = want;
    }
    *projection = want_projection;
}

/// The views the corner draws `plan`'s fields from, each a camera's pose and lens in the record
/// frame: the along-shot eye at every one of [`ORBIT_SAMPLES`] spins of a full turn (the glass and
/// damaged frames, the kill cam's lesson among them), and in a record its verdict
/// opens in the slice ([`Plan::verdict`], whichever frame a view draws it in) the slice's
/// orthographic eye. The fields' pictures take their pitch from these, at the detail of each
/// view that shows them ([`super::picture::pitch_of`]); the x-ray and the gunner's sight see the
/// fields at the pitch these give.
pub(super) fn field_sightings(plan: &Plan) -> Vec<(Transform, Projection)> {
    let far = shot_distance(plan);
    let turn = std::f32::consts::TAU / ORBIT_SAMPLES as f32;
    let mut sightings: Vec<_> = (0..ORBIT_SAMPLES)
        .map(|k| along_shot(plan, turn * k as f32, far))
        .collect();
    if plan.verdict.map(CornerKind::of) == Some(CornerKind::Slice) {
        let (knobs, stage) = (Knobs::default(), Stage::default());
        sightings.push(framing(plan, CornerKind::Slice, 0.0, &knobs, &stage));
    }
    sightings
}

/// The corner camera for frame `kind` at corner time `c`.
fn framing(
    plan: &Plan,
    kind: CornerKind,
    c: f32,
    knobs: &Knobs,
    stage: &Stage,
) -> (Transform, Projection) {
    let half_fov = 0.5 * CORNER_FOV_DEG.to_radians();
    let far = || {
        stage
            .shot_fit
            .map_or_else(|| shot_distance(plan), |fit| fit.distance)
    };
    let hold_from = pace(plan, kind).hold_from;
    let motion = |rate_deg: f32, from: f32| {
        if knobs.reduce_motion {
            0.0
        } else {
            rate_deg.to_radians() * (c - from).max(0.0)
        }
    };
    // The eye stands where the metre figures put it, on `direction` from the `wide` sphere (centre,
    // radius) that frames, and so as clear of the hull as the main gun's view; a small calibre's
    // tighter `tight` sphere is framed by aiming at it and narrowing the field, never by closing
    // the distance. Where the reach leaves the metres in force the two spheres are one and the
    // field is the corner's own.
    let aim = |wide: (Vec3, f32), tight: (Vec3, f32), direction: Vec3, up: Vec3, margin: f32| {
        let eye = wide.0 + direction * (wide.1 * margin / half_fov.sin());
        let half = (tight.1 * margin / eye.distance(tight.0).max(1e-3))
            .clamp(1e-4, half_fov.sin())
            .asin();
        (
            Transform::from_translation(eye).looking_at(tight.0, up),
            Projection::Perspective(PerspectiveProjection {
                fov: 2.0 * half,
                ..default()
            }),
        )
    };
    match kind {
        CornerKind::Glass => along_shot(plan, motion(timeline::ORBIT_DEG_S, 0.0), far()),
        CornerKind::Damaged => along_shot(plan, motion(timeline::DRIFT_DEG_S, hold_from), far()),
        CornerKind::Slice => {
            let normal = slice_plane(plan).out;
            let up = (Vec3::Y - normal * normal.y)
                .try_normalize()
                .unwrap_or_else(|| normal.any_orthonormal_vector());
            let tight = slice_frame(
                plan,
                normal,
                up,
                plan.reach(SLICE_LEAD_M),
                plan.reach(SLICE_MIN_HEIGHT_M),
            );
            (
                Transform::from_translation(tight.center + normal * 10.0).looking_to(-normal, up),
                Projection::Orthographic(OrthographicProjection {
                    scaling_mode: ScalingMode::AutoMin {
                        min_width: tight.width * 1.1,
                        min_height: tight.height * 1.1,
                    },
                    ..OrthographicProjection::default_3d()
                }),
            )
        }
        CornerKind::Ricochet => {
            let Some(bounce) = plan.bounces.first() else {
                return along_shot(plan, motion(timeline::DRIFT_DEG_S, 0.0), far());
            };
            // The eye on the normal of the plane through both legs, so the angle shows at its
            // true size; above the plane when the legs are level.
            let mut normal = bounce
                .incoming
                .cross(bounce.outgoing)
                .try_normalize()
                .unwrap_or_else(|| {
                    bounce
                        .incoming
                        .cross(Vec3::Y)
                        .try_normalize()
                        .unwrap_or(Vec3::X)
                });
            if normal.dot(Vec3::Y) < 0.0
                || (normal.y.abs() < 1e-3 && normal.dot(bounce.normal) < 0.0)
            {
                normal = -normal;
            }
            let points = |leg: f32| {
                [
                    bounce.point - bounce.incoming * leg,
                    bounce.point + bounce.outgoing * leg,
                    bounce.point,
                ]
            };
            let (wide_center, wide_radius) = enclose(&points(LEG_FRAME_M));
            let (center, radius) = framed(plan, &points(plan.reach(LEG_FRAME_M)));
            // The struck face's normal points up the frame: the legs open above the face.
            let up = (bounce.normal - normal * bounce.normal.dot(normal))
                .try_normalize()
                .unwrap_or_else(|| normal.any_orthonormal_vector());
            let drift = motion(timeline::DRIFT_DEG_S, hold_from);
            let direction = Quat::from_axis_angle(up, drift) * normal;
            aim(
                (wide_center, wide_radius.max(0.6)),
                (center, radius.max(plan.reach(0.6))),
                direction,
                up,
                1.15,
            )
        }
    }
}

/// The Pen and Damaged frames' camera: the eye looks at the impact from the shooter's side, along
/// the shot's own direction at first contact turned [`SHOT_NUDGE_DEG`] off it, so the path reads as
/// a line rather than a dot, and frames the whole tank's bounds whatever the calibre or the hit's
/// extent. The line along the shot is clear up to the first impact, because the round travelled
/// it; the eye's sightline to the impact lies the nudge off that line.
///
/// The nudge turns about `Y × shot`, lifting the eye toward the vertical. A vertical shot has no
/// such axis and turns about the record frame's longitudinal axis (Z) instead, so its eye stands
/// above the tank to one side. The camera stays upright: its up is the world vertical, except when
/// it looks straight up or down, where it is the shot's horizontal heading, so the path runs up the
/// frame.
/// The eye turns `spin` (rad) about the vertical through the bounds' centre, keeping its distance
/// and height, so the frame's slow orbit starts on the shot line.
///
/// The eye stands `far` from the bounds' centre: [`shot_distance`] for this `plan`,
/// which holds through every `spin`.
fn along_shot(plan: &Plan, spin: f32, far: f32) -> (Transform, Projection) {
    let (center, _) = shot_sphere(plan);
    let (toward_eye, up) = shot_sightline(plan);
    let turn = Quat::from_rotation_y(spin);
    let eye = center + turn * (shot_eye(plan, toward_eye, center, far) - center);
    (
        Transform::from_translation(eye).looking_at(center, turn * up),
        Projection::Perspective(PerspectiveProjection {
            fov: CORNER_FOV_DEG.to_radians(),
            ..default()
        }),
    )
}

/// The along-shot eye's distance from the bounds' centre for `plan`.
///
/// It fits the tank's bounding box: the smallest distance on the sightline at which the box,
/// scaled about its centre by [`BOUNDS_MARGIN`], lies inside the vertical field and the corner's
/// horizontal one ([`super::hud::ASPECT`] wider), at every one of [`ORBIT_SAMPLES`] spins of a full
/// turn. Invariant: it does not depend on the spin, so the eye holds it through the whole orbit and
/// the frame never breathes; a full turn covers every spin a frame of any length reaches. Without
/// bounds it fits the sphere around the framed points to the vertical field.
fn shot_distance(plan: &Plan) -> f32 {
    let half_fov = 0.5 * CORNER_FOV_DEG.to_radians();
    let (center, radius) = shot_sphere(plan);
    let (toward_eye, up) = shot_sightline(plan);
    match plan.tank_bounds {
        Some((lo, hi)) => box_distance(center, 0.5 * (hi - lo), up, half_fov, |far| {
            shot_eye(plan, toward_eye, center, far)
        }),
        None => radius * BOUNDS_MARGIN / half_fov.sin(),
    }
}

/// The along-shot frames' centre and the sphere around it: the tank's bounds', else the framed
/// points'.
fn shot_sphere(plan: &Plan) -> (Vec3, f32) {
    match plan.tank_bounds {
        Some((lo, hi)) => (0.5 * (lo + hi), 0.5 * (hi - lo).length()),
        None => enclose(&plan.framed_points()),
    }
}

/// The along-shot sightline's direction from the impact toward the eye, and the camera's up
/// (see [`along_shot`]).
fn shot_sightline(plan: &Plan) -> (Vec3, Vec3) {
    let shot = plan.line.direction_at(plan.contact_arc - 1e-3);
    let lift = Vec3::Y.cross(shot);
    let axis = if lift.length() > VERTICAL_SIN {
        lift.normalize()
    } else {
        Vec3::Z
    };
    let toward_eye = Quat::from_axis_angle(axis, SHOT_NUDGE_DEG.to_radians()) * -shot;
    // A vertical sightline has no horizontal heading; the nudge axis supplies its up.
    let up = if Vec3::Y.cross(toward_eye).length() > VERTICAL_SIN {
        Vec3::Y
    } else {
        Vec3::new(shot.x, 0.0, shot.z)
            .try_normalize()
            .unwrap_or(axis)
    };
    (toward_eye, up)
}

/// The eye on the sightline `toward_eye` from the impact, `far` from `center`: the positive root
/// of `|q + e·t| = far` for `q` the impact off the centre, real while `|q| ≤ far`, which holds for
/// an impact inside the bounds at any distance that fits them.
fn shot_eye(plan: &Plan, toward_eye: Vec3, center: Vec3, far: f32) -> Vec3 {
    let q = plan.impact_point - center;
    let b = toward_eye.dot(q);
    let t = -b + (b * b - q.length_squared() + far * far).max(0.0).sqrt();
    plan.impact_point + toward_eye * t
}

/// The smallest distance from `center` at which the eye `eye_at(distance)`, looking at `center`
/// with `up`, holds the box of half-extents `half` about `center`, scaled by [`BOUNDS_MARGIN`],
/// inside the field of vertical half-angle `half_fov` at the corner's aspect, the box turned about
/// the vertical through `center` to each of [`ORBIT_SAMPLES`] spins of a full turn (turning the box
/// back is turning the eye on).
///
/// A bisection of [`FIT_STEPS`] steps between zero and the box's sphere distance (the scaled
/// sphere's tangent cone at the vertical half-field lies inside the frustum, so that distance
/// fits). It keeps its upper end on a fitting distance, so the result always fits at every sample:
/// conservative, never under; where fitting holds at every distance beyond some edge, it is that
/// edge to within the last step.
fn box_distance(
    center: Vec3,
    half: Vec3,
    up: Vec3,
    half_fov: f32,
    eye_at: impl Fn(f32) -> Vec3,
) -> f32 {
    let tan_v = half_fov.tan();
    let tan_h = tan_v * super::hud::ASPECT;
    let corners: [Vec3; 8] = std::array::from_fn(|k| {
        BOUNDS_MARGIN
            * Vec3::new(
                if k & 1 == 0 { -half.x } else { half.x },
                if k & 2 == 0 { -half.y } else { half.y },
                if k & 4 == 0 { -half.z } else { half.z },
            )
    });
    let fits = |far: f32| {
        let eye = eye_at(far);
        let to_view = Transform::from_translation(eye)
            .looking_at(center, up)
            .rotation
            .inverse();
        (0..ORBIT_SAMPLES).all(|k| {
            let back =
                Quat::from_rotation_y(-std::f32::consts::TAU * k as f32 / ORBIT_SAMPLES as f32);
            corners.iter().all(|&r| {
                let v = to_view * (center + back * r - eye);
                let depth = -v.z;
                depth > 0.0 && v.y.abs() <= depth * tan_v && v.x.abs() <= depth * tan_h
            })
        })
    };
    let (mut lo, mut hi) = (0.0, half.length() * BOUNDS_MARGIN / half_fov.sin());
    for _ in 0..FIT_STEPS {
        let mid = 0.5 * (lo + hi);
        if fits(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// The slice's frame on its plane: centre, and width and height across and up the plane at a 1.6
/// aspect, at most [`FRAME_CALIBRES`] calibres either side of the stop (else the contact).
struct SliceFrame {
    center: Vec3,
    width: f32,
    height: f32,
}

/// The slice frame for a `lead` before the first crossing and past the stop (that shortened by
/// 0.6), at least `min_height` tall across the shot.
fn slice_frame(plan: &Plan, normal: Vec3, up: Vec3, lead: f32, min_height: f32) -> SliceFrame {
    let d = plan.chord_direction();
    let start = plan
        .crossings
        .first()
        .map_or(plan.impact_point, |crossing| crossing.entry)
        - d * lead;
    let end = plan.stop.unwrap_or(plan.line.at(plan.end_arc)) + d * (lead * 0.6);
    let right = (-normal).cross(up);
    let width = (end - start).dot(right).abs();
    let height = ((end - start).dot(up).abs() + 6.0 * plan.calibre)
        .max(min_height)
        .max(width / 1.6);
    let width = width.max(height * 1.6);
    let cap = FRAME_CALIBRES * plan.calibre;
    if 0.5 * width <= cap {
        return SliceFrame {
            center: 0.5 * (start + end),
            width,
            height,
        };
    }
    SliceFrame {
        center: plan.stop.unwrap_or(plan.impact_point),
        width: 2.0 * cap,
        height: 2.0 * cap / 1.6,
    }
}

/// The sphere the corner frames: the one around `points`, or, when that is wider than
/// [`FRAME_CALIBRES`] calibres, one that wide about the stop, else the contact.
fn framed(plan: &Plan, points: &[Vec3]) -> (Vec3, f32) {
    let (center, radius) = enclose(points);
    let cap = FRAME_CALIBRES * plan.calibre;
    if radius <= cap {
        return (center, radius);
    }
    (plan.stop.unwrap_or(plan.impact_point), cap)
}

/// The centre and radius of a sphere around `points`.
fn enclose(points: &[Vec3]) -> (Vec3, f32) {
    let (lo, hi) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
        (lo.min(*p), hi.max(*p))
    });
    let center = 0.5 * (lo + hi);
    let radius = points
        .iter()
        .map(|p| p.distance(center))
        .fold(0.0, f32::max);
    (center, radius)
}

#[cfg(test)]
mod tests {
    use super::super::hud::ASPECT;
    use super::super::picture::tests::DETAIL;
    use super::super::plan::LEG_EPS_M;
    use super::super::plan::tests::Library;
    use super::*;
    use crate::damage_cam::shapes::TankShapes;
    use crate::damage_cam::{PenetrationReport, RoundEnd};

    /// Tolerance on a drawn position (m): DERIVED, f32 rounding of a transform over a few metres
    /// is under 1e-5 m.
    const POSITION_TOL_M: f32 = 1.0e-4;

    /// The model's bounds in scene 0, every mesh's accessor bounds carried through the transforms of
    /// its node and all its ancestors.
    fn scene_bounds(document: &gltf::Document) -> (Vec3, Vec3) {
        fn walk(node: gltf::Node, parent: Mat4, bounds: &mut (Vec3, Vec3)) {
            let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            if let Some(mesh) = node.mesh() {
                for primitive in mesh.primitives() {
                    let b = primitive.bounding_box();
                    for corner in 0..8 {
                        let pick = |bit: usize, axis: usize| {
                            if corner & bit == 0 {
                                b.min[axis]
                            } else {
                                b.max[axis]
                            }
                        };
                        let p =
                            world.transform_point3(Vec3::new(pick(1, 0), pick(2, 1), pick(4, 2)));
                        bounds.0 = bounds.0.min(p);
                        bounds.1 = bounds.1.max(p);
                    }
                }
            }
            for child in node.children() {
                walk(child, world, bounds);
            }
        }
        let mut bounds = (Vec3::MAX, Vec3::MIN);
        let scene = document.scenes().next().expect("a scene");
        for node in scene.nodes() {
            walk(node, Mat4::IDENTITY, &mut bounds);
        }
        bounds
    }

    /// Whether the scene's bounds are `model`'s diameter across, its tip at the origin and its body
    /// along +Z for its length: what the scale law and the nose placement assume.
    fn model_fits(model: &BodyModel, (lo, hi): (Vec3, Vec3)) -> bool {
        let size = hi - lo;
        (size.x - model.diameter_m).abs() < 1e-3
            && (size.y - model.diameter_m).abs() < 1e-3
            && lo.z.abs() < 1e-4
            && (hi.z - model.length_m).abs() < 1e-3
            && (lo.x + hi.x).abs() < 1e-4
            && (lo.y + hi.y).abs() < 1e-4
    }

    /// Every embedded round model, as scene 0 places it (every ancestor's transform included), is
    /// its metadata's diameter across, its tip at the origin and its body along +Z for its
    /// metadata's length: the frame both views place a model by. A mesh node of identity transform
    /// under a scaled parent fails it (FIXTURE DATA: a synthetic body under a 2× parent).
    #[test]
    fn every_round_model_has_its_tip_at_the_origin() {
        for model in BodyModel::shipped() {
            let path = crate::assets::asset_root().join(model.scene);
            let document = gltf::Gltf::open(&path).unwrap().document;
            let bounds = scene_bounds(&document);
            assert!(model_fits(model, bounds), "{}: {bounds:?}", model.scene);
        }
        // FIXTURE DATA: a synthetic body; parent scale must participate in the bounds.
        let model = BodyModel {
            scene: "fixture.glb",
            diameter_m: 0.06,
            length_m: 0.4,
        };
        for scale in [1.0, 2.0] {
            let half = model.diameter_m * 0.5;
            let text = serde_json::json!({
                "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
                "nodes": [{"scale": [scale, scale, scale], "children": [1]}, {"mesh": 0}],
                "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
                "buffers": [{"byteLength": 36}],
                "bufferViews": [{"buffer": 0, "byteLength": 36}],
                "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                    "min": [-half, -half, 0.0], "max": [half, half, model.length_m]}]
            })
            .to_string();
            let document = gltf::Gltf::from_slice(text.as_bytes()).unwrap().document;
            assert_eq!(model_fits(&model, scene_bounds(&document)), scale == 1.0);
        }
    }

    /// The game's damage-model view: model identity selects both scene and material. A second
    /// model must replace the first even when the record calibre is unchanged. FIXTURE DATA:
    /// two body models and in-memory scene/material handles, with the same recorded path.
    #[test]
    fn the_stage_switches_scene_and_material_by_authored_body_identity() {
        static FIRST: BodyModel = BodyModel {
            scene: "first.glb",
            diameter_m: 0.04,
            length_m: 0.2,
        };
        static SECOND: BodyModel = BodyModel {
            scene: "second.glb",
            diameter_m: 0.08,
            length_m: 0.5,
        };
        let library = Library::load();
        let record = &library.records[0];
        let shapes = super::super::plan::tests::shapes(&record.report);
        let mut exhibits = Exhibits::default();
        for model in [&FIRST, &SECOND] {
            let mut plan = Plan::new(&record.report, &shapes);
            plan.body = Some(model);
            exhibits.0.push(super::super::Exhibit {
                plan: Arc::new(plan),
                stance: Default::default(),
                cut: None,
            });
        }
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<WorldAsset>()
            .init_asset::<StandardMaterial>()
            .init_resource::<Stage>()
            .insert_resource(exhibits)
            .insert_resource(Corner {
                showing: Some(super::super::Showing {
                    record: 0,
                    turn: 0,
                    kind: CornerKind::Glass,
                    c: 1.0,
                    opacity: 1.0,
                    scale: 1.0,
                    remaining: 1.0,
                    surface: super::super::Surface::Corner,
                }),
                fading: None,
            })
            .add_systems(Update, prepare_round);
        let root = app
            .world_mut()
            .spawn((Transform::IDENTITY, Visibility::Hidden, StageShell))
            .id();
        let mut expected = Vec::new();
        for model in [&FIRST, &SECOND] {
            let scene = app
                .world_mut()
                .resource_mut::<Assets<WorldAsset>>()
                .add(WorldAsset::new(World::new()));
            let material = app
                .world_mut()
                .resource_mut::<Assets<StandardMaterial>>()
                .add(StandardMaterial::default());
            expected.push((scene.id(), material.id()));
            app.world_mut()
                .resource_mut::<Stage>()
                .round_models
                .insert(model.scene, (scene, material));
        }
        for (index, (scene, material)) in expected.into_iter().enumerate() {
            app.world_mut()
                .resource_mut::<Corner>()
                .showing
                .as_mut()
                .unwrap()
                .record = index;
            app.update();
            assert_eq!(
                app.world().get::<WorldAssetRoot>(root).unwrap().0.id(),
                scene
            );
            assert_eq!(
                app.world().resource::<Stage>().round_material.id(),
                material
            );
        }
    }

    /// The game's damage-model view: diagram calibre cannot resize the authored body. Both body
    /// models keep their own width and length, including the shortened nose proxy after a burst.
    /// FIXTURE DATA: two distinct body dimensions, each under different diagram calibres.
    #[test]
    fn body_dimensions_are_independent_of_diagram_calibre() {
        static FIRST: BodyModel = BodyModel {
            scene: "first.glb",
            diameter_m: 0.04,
            length_m: 0.2,
        };
        static SECOND: BodyModel = BodyModel {
            scene: "second.glb",
            diameter_m: 0.08,
            length_m: 0.5,
        };
        let library = Library::load();
        let record = &library.records[0];
        let mut plan = Plan::new(
            &record.report,
            &super::super::plan::tests::shapes(&record.report),
        );
        for model in [&FIRST, &SECOND] {
            plan.body = Some(model);
            for calibre in [model.diameter_m, 3.0 * model.diameter_m] {
                plan.calibre = calibre;
                let pose = shell_transform(&plan, plan.contact_arc, 0.4);
                assert_eq!(pose.scale, Vec3::new(1.0, 1.0, 0.4));
                assert_eq!(shell_length(&plan), model.length_m);
                let tail = pose.transform_point(Vec3::Z * model.length_m);
                assert!((tail.distance(pose.translation) - 0.4 * model.length_m).abs() < 1.0e-6);
            }
        }
    }

    /// The game's damage-model view: the registered round's authored presence is the stage's,
    /// and an unregistered synthetic clip draws no invented body. The wire already carries the
    /// registry identity, so this mapping needs no additional serialized model identity.
    #[test]
    fn a_record_draws_only_its_rounds_authored_body() {
        let library = Library::load();
        let mut report = library.records[0].report.clone();
        let shapes = super::super::plan::tests::shapes(&report);
        let rounds = crate::rounds::RoundRegistry::shipped();
        for key in rounds.keys() {
            report.round = key.to_owned();
            let plan = Plan::new(&report, &shapes);
            assert_eq!(plan.body, rounds.body_model(key).unwrap());
            if plan.body.is_none() {
                assert!(Playing::new(&plan, 2.0, false).shell().is_none());
            }
        }
        report.synthetic = true;
        report.round = "unregistered synthetic probe".into();
        let plan = Plan::new(&report, &shapes);
        assert!(plan.body.is_none());
        assert!(Playing::new(&plan, 2.0, false).shell().is_none());
    }

    /// For every record: the shell sets off from the drawn span's start once the frame
    /// has opened, reaches the span's end at its pace's travel end, and is drawn nose first on the line
    /// at the record's calibre, along its body at the share of it drawn; a round the record has
    /// rest keeps its nose on the record's last point to the end of the frame, drawn whole or, past
    /// a burst, as what of it the record has fly on (`a_burst_draws_only_what_flies_on`), and one
    /// the record has leave is never drawn under reduce motion (its run past the path:
    /// `a_round_that_left_runs_on_past_its_last_node`).
    #[test]
    fn the_shell_ends_where_the_record_ends() {
        let library = Library::load();
        for record in &library.records {
            let plan = &record.plan;
            let kind = plan.kind;
            let pace = pace(plan, kind);
            let (from, to) = (timeline::OPEN_S, pace.travel_end);
            let name = record.stem.as_str();
            assert!(
                (head_arc(plan, from, false) - plan.start_arc).abs() < 1e-5,
                "{name}"
            );
            assert!(
                (head_arc(plan, to, false) - plan.end_arc).abs() < 1e-3,
                "{name}"
            );
            let samples = 16;
            let step = (to - from) / samples as f32;
            for k in 0..=samples {
                let c = from + step * k as f32;
                let head = head_arc(plan, c, false);
                let Some(share) = shell_share(plan, c, false) else {
                    continue;
                };
                let pose = shell_transform(plan, head, share);
                assert!(
                    pose.translation.distance(plan.line.at(head)) < POSITION_TOL_M,
                    "{name}: the nose is off the line"
                );
                let forward = pose.rotation * Vec3::NEG_Z;
                // Within a model length past a bend the body pivots across it, nose still ahead.
                let line = &plan.line;
                let straight = line.leg_after((head - shell_length(plan)).max(0.0))
                    == line.leg_after(head - 2.0 * LEG_EPS_M);
                let lead = if straight { 1.0 - 1e-5 } else { 0.0 };
                assert!(
                    forward.dot(line.direction_at(head)) > lead,
                    "{name}: the nose does not lead"
                );
                let across = pose.scale.x
                    * plan
                        .body
                        .expect("a drawn shell has its authored model")
                        .diameter_m;
                assert!(
                    (across - plan.body.unwrap().diameter_m).abs() < 1e-6,
                    "{name}: {across}"
                );
                assert_eq!(
                    pose.scale.x, 1.0,
                    "{name}: the authored body stays unscaled"
                );
                assert_eq!(pose.scale.y, pose.scale.x, "{name}");
                assert!((pose.scale.z - pose.scale.x * share).abs() < 1e-6, "{name}");
            }
            let last = *plan.line.points.last().unwrap();
            match record.report.end {
                RoundEnd::Left { .. } => {
                    assert!(shell_share(plan, to, true).is_none(), "{name}");
                }
                RoundEnd::Rest { .. } => {
                    // The whole shell, or what of it a burst left flying.
                    let left = plan.body.and_then(|_| match &record.report.burst {
                        Some(_) => flies_on(&record.report),
                        None => Some(1.0),
                    });
                    for reduce in [false, true] {
                        let end = pace.duration;
                        let share = shell_share(plan, end, reduce);
                        assert!(same_share(share, left), "{name}: {share:?}, not {left:?}");
                        let nose = plan.line.at(head_arc(plan, end, reduce));
                        assert!(nose.distance(last) < 1e-4, "{name}");
                    }
                }
            }
            for s in [plan.contact_arc, plan.end_arc] {
                let at = time_at_arc(plan, s, false);
                assert!((head_arc(plan, at, false) - s).abs() < 1e-3, "{name}");
            }
        }
    }

    /// A round the record has leave the tank runs on past its path's last node, which is where the
    /// record stops logging its flight, not where the round stopped: from the corner time its nose
    /// reaches that node the shell stays drawn, its nose on the last leg produced at that leg's
    /// record speed over [`timeline::REPLAY_SLOWDOWN`]; its body aligns after a model length
    /// clears the last bend. The corner, the
    /// lesson and the x-ray place the shell by this. Each leaving record plays as recorded and cut
    /// 5 cm past the point it left (fixture data), its last node then well inside the frame, so
    /// neither a nose clamped to the last node nor a shell hidden there passes. The trail
    /// [`spawn_record`] lays runs on to the shell's tail, so a trail that stops at the last node
    /// fails too.
    #[test]
    fn a_round_that_left_runs_on_past_its_last_node() {
        use crate::damage_cam::PathPoint;
        let library = Library::load();
        let mut leaving = 0;
        for (index, record) in library.records.iter().enumerate() {
            let RoundEnd::Left { at } = record.report.end else {
                continue;
            };
            let at = Vec3::from(at);
            let mut cut = record.report.clone();
            let k = cut
                .path
                .iter()
                .position(|p| Vec3::from(p.point).distance(at) < 1.0e-5)
                .expect("where the round left is a point of its path");
            let next = cut.path[k + 1];
            let leg = Vec3::from(next.point) - at;
            cut.path.truncate(k + 1);
            cut.path.push(PathPoint {
                t: cut.path[k].t + (next.t - cut.path[k].t) * 0.05 / leg.length(),
                point: (at + leg.normalize() * 0.05).to_array(),
            });
            let cut_plan = Plan::new(&cut, &TankShapes::met(library.tank, &cut));
            let name = record.stem.as_str();
            for (plan, played) in [(&*record.plan, "as recorded"), (&cut_plan, "cut")] {
                let line = &plan.line;
                let n = line.points.len() - 1;
                let (direction, speed) = (line.leg_direction(n), line.leg_speed(n).unwrap());
                let reached = time_at_arc(plan, line.length(), false);
                for k in 1..=8 {
                    let c = reached + 0.25 * k as f32;
                    let share = shell_share(plan, c, false);
                    if plan.body.is_none() {
                        assert!(share.is_none(), "{name}: no authored body is drawn");
                        continue;
                    }
                    let share = share.unwrap_or_else(|| panic!(
                            "{name} {played}: an authored body is hidden at {c} s, past its last node"
                        ));
                    let head = head_arc(plan, c, false);
                    let run = (c - reached) / timeline::REPLAY_SLOWDOWN * speed;
                    assert!(
                        (head - line.length() - run).abs() < 1e-3,
                        "{name} {played}: {} m past the last node, not {run}",
                        head - line.length()
                    );
                    let pose = shell_transform(plan, head, share);
                    let nose = line.points[n] + direction * (head - line.length());
                    assert!(
                        pose.translation.distance(nose) < POSITION_TOL_M,
                        "{name} {played}: the nose is off the last leg"
                    );
                    assert!(
                        (pose.rotation * Vec3::NEG_Z).dot(direction) > 1.0 - 1e-5,
                        "{name} {played}: the body is off the last leg"
                    );
                }
                assert!(shell_share(plan, reached + 1.0, true).is_none(), "{name}");
            }
            let plan = &record.plan;
            let mut app = staged(&library, index, plan.kind);
            let c = time_at_arc(plan, plan.line.length(), false) + 0.5;
            let head = head_arc(plan, c, false);
            let (tail_arc, tail) = trail_end(plan, head, shell_share(plan, c, false));
            assert!(tail_arc > plan.line.length(), "{name}");
            let world = app.world_mut();
            let mut segs = world.query::<&LineSeg>();
            let reaches_tail = segs.iter(world).any(|seg| {
                trail_span(plan, seg.from, seg.to, (tail_arc, tail))
                    .is_some_and(|(_, b)| b.distance(tail) < POSITION_TOL_M)
            });
            assert!(reaches_tail, "{name}: the trail stops short of the tail");
            leaving += 1;
        }
        assert!(leaving > 0, "a record leaves the tank");
    }

    /// Every record's nose crosses each leg of its drawn span at that leg's own record speed over
    /// [`timeline::REPLAY_SLOWDOWN`]: read off the record's path (length over the derived time
    /// span), so the shell slows exactly where the record says it slowed and nowhere else. The
    /// corner, the kill cam's lesson and the x-ray all place the shell by this clock. The library
    /// holds a record whose legs differ in speed by more than a quarter, so neither a span-over-
    /// window pace nor one speed for every leg passes.
    #[test]
    fn the_nose_runs_each_leg_at_its_record_speed() {
        let library = Library::load();
        let mut legs = 0;
        let mut spread: f32 = 1.0;
        for record in &library.records {
            let plan = &record.plan;
            let name = record.stem.as_str();
            let mut speeds: Vec<f32> = Vec::new();
            for pair in record.report.path.windows(2) {
                let (a, b) = (Vec3::from(pair[0].point), Vec3::from(pair[1].point));
                let dt = pair[1].t - pair[0].t;
                if dt <= 0.0 || a.distance(b) < 1e-3 {
                    continue;
                }
                let speed = a.distance(b) / dt;
                let lo = plan.line.arc_of(a).max(plan.start_arc);
                let hi = plan.line.arc_of(b).min(plan.end_arc);
                if hi - lo < 1e-2 {
                    continue;
                }
                let (c0, c1) = (time_at_arc(plan, lo, false), time_at_arc(plan, hi, false));
                let (ca, cb) = (c0 + 0.25 * (c1 - c0), c0 + 0.75 * (c1 - c0));
                let shown = (head_arc(plan, cb, false) - head_arc(plan, ca, false)) / (cb - ca);
                let want = speed / timeline::REPLAY_SLOWDOWN;
                assert!(
                    (shown - want).abs() <= 1e-3 * want,
                    "{name}: {shown} m per corner-s on a {speed} m/s leg"
                );
                speeds.push(speed);
                legs += 1;
            }
            if let (Some(fast), Some(slow)) = (
                speeds.iter().copied().reduce(f32::max),
                speeds.iter().copied().reduce(f32::min),
            ) {
                spread = spread.max(fast / slow);
            }
        }
        assert!(legs > 0, "a record crosses a leg");
        assert!(
            spread > 1.25,
            "the library's legs differ in speed: {spread}"
        );
    }

    /// The game's damage-model view must fit a full body between successive reached faces at
    /// their shared apex, nose still leading. Fixture: two parallel faces 10 mm apart and a
    /// 250 mm body; a latest-face-only pose sends its tail through the preceding face. The
    /// synthetic path keeps this invariant independent of the scenario library's future records.
    #[test]
    fn a_folded_body_keeps_both_faces_at_the_next_apex() {
        use super::super::plan::{Bounce, Polyline};
        const BODY: crate::rounds::BodyModel = crate::rounds::BodyModel {
            scene: "fixture",
            diameter_m: 0.02,
            length_m: 0.25,
        };
        let mut plan = Plan::bare(&TankShapes::default(), Vec::new());
        plan.body = Some(&BODY);
        let points = vec![
            Vec3::new(-1.0, 0.0, -1.0),
            Vec3::ZERO,
            Vec3::new(-0.01, 0.0, 0.01),
            Vec3::new(0.0, 0.0, 0.02),
        ];
        let mut arc = vec![0.0];
        for leg in points.windows(2) {
            arc.push(arc.last().unwrap() + leg[0].distance(leg[1]));
        }
        for (i, normal) in [(1, Vec3::NEG_X), (2, Vec3::X)] {
            let incoming = (points[i] - points[i - 1]).normalize();
            plan.bounces.push(Bounce {
                point: points[i],
                normal,
                incoming,
                outgoing: incoming - 2.0 * incoming.dot(normal) * normal,
                arc: arc[i],
            });
        }
        let head = arc[2];
        plan.line = Polyline {
            points,
            arc,
            times: Vec::new(),
            energy: Vec::new(),
        };
        for head in [head.next_down(), head, head.next_up()] {
            let pose = shell_transform(&plan, head, 1.0);
            let tail = pose.transform_point(Vec3::Z * BODY.length_m);
            assert!(pose.translation.distance(plan.line.at(head)) < POSITION_TOL_M);
            assert!((pose.rotation * Vec3::NEG_Z).dot(plan.line.direction_at(head)) > 0.0);
            for bounce in plan.bounces.iter().filter(|bounce| bounce.arc <= head) {
                assert!((bounce.point - tail).dot(bounce.normal) < POSITION_TOL_M);
            }
        }
        // Fixture: a corner with two independent normal bounds needs both constraints at once.
        let axis = face_safe_body(
            Vec3::ONE.normalize(),
            Vec3::Z,
            &[(Vec3::X, 0.1), (Vec3::Y, 0.1)],
        );
        assert!(axis.x <= 0.1 + POSITION_TOL_M && axis.y <= 0.1 + POSITION_TOL_M);
        assert!(axis.z > 0.0 && (axis.length() - 1.0).abs() < POSITION_TOL_M);
    }

    /// The game's damage-model view places a body at every corner the sim's path reaches. Fixture:
    /// three reflections within one model length off faces of outward normals +X, +Y and +Z, the
    /// nose 0.3 L off the first two and just past the third apex, travelling (1, 1, 1)/sqrt 3. No
    /// leading unit axis clears all three: its travel component is at most
    /// `(2 * 0.3 - sqrt(1 - 2 * 0.3^2)) / sqrt 3 < 0` (DERIVED). The pose keeps the latest two faces
    /// and leads; a pose that demanded all three would have no body to draw.
    #[test]
    fn a_corner_tighter_than_the_model_still_draws_a_leading_body() {
        let travel = Vec3::ONE.normalize();
        let planes = [(Vec3::Z, 0.0), (Vec3::Y, 0.3), (Vec3::X, 0.3)];
        assert!(leading_body(travel, travel, &planes).is_none());
        let axis = face_safe_body(travel, travel, &planes);
        assert!(axis.dot(travel) > 0.0 && (axis.length() - 1.0).abs() < POSITION_TOL_M);
        assert!(axis.z <= POSITION_TOL_M && axis.y <= 0.3 + POSITION_TOL_M);
    }

    /// Past a bounce the shell stays on the struck face's outer side, as the record's path does:
    /// for every record that bounces, the model's nose and tail stand no deeper than
    /// [`POSITION_TOL_M`] behind the face's plane at every sample across the first two model
    /// lengths past each apex, up to the next reflection. The nose leads its leg at every pose.
    #[test]
    fn the_shell_never_sinks_into_the_face_it_glances_off() {
        let library = Library::load();
        let mut bounces = 0;
        for record in &library.records {
            let plan = &record.plan;
            if plan.body.is_none() {
                continue;
            } // No body is drawn for this round.
            let length = shell_length(plan);
            let samples = 32;
            for (index, bounce) in plan.bounces.iter().enumerate() {
                let end = plan
                    .bounces
                    .get(index + 1)
                    .map_or(bounce.arc + 2.0 * length, |next| {
                        next.arc.min(bounce.arc + 2.0 * length)
                    });
                for k in 0..=samples {
                    let head = bounce.arc + (end - bounce.arc) * k as f32 / samples as f32;
                    let pose = shell_transform(plan, head, 1.0);
                    let tail = pose.transform_point(Vec3::Z * length);
                    assert!(
                        (pose.rotation * Vec3::NEG_Z).dot(plan.line.direction_at(head)) > 0.0,
                        "{}: bounce {index} puts the nose behind travel",
                        record.stem
                    );
                    for (part, p) in [("nose", pose.translation), ("tail", tail)] {
                        let depth = (bounce.point - p).dot(bounce.normal);
                        assert!(
                            depth < POSITION_TOL_M,
                            "{}: bounce {index}, the {part} stands {depth} m inside the face {} m past the apex",
                            record.stem,
                            head - bounce.arc
                        );
                    }
                }
                bounces += 1;
            }
        }
        assert!(bounces > 0, "a record bounces");
    }

    /// The share of the round the record has fly on from its burst, read off the record: the nose
    /// mass over the round's, from a burst in flight; none from a round that burst at rest.
    fn flies_on(report: &PenetrationReport) -> Option<f32> {
        let burst = report.burst.as_ref()?;
        (burst.speed_mps > 0.0).then(|| burst.nose_kg / report.projectile.mass_kg)
    }

    /// Whether two drawn shares are the same, to f32 rounding.
    fn same_share(a: Option<f32>, b: Option<f32>) -> bool {
        match (a, b) {
            (Some(a), Some(b)) => (a - b).abs() < 1e-6,
            (a, b) => a.is_none() && b.is_none(),
        }
    }

    /// From the corner time the record bursts on, the shell is drawn only as what flies on: for a
    /// round that burst at rest, nothing; from a burst in flight its nose piece, the model's front
    /// at the nose's share of the round's mass read off the record, its nose on the line where the
    /// record's clock has it, parked at the path's end. Before the burst the whole model is drawn.
    /// The corner, the lesson and the x-ray place the shell by this. A controlled at-rest variant
    /// covers zero carried speed independently of the library's verdicts; moving records cover
    /// the shortened nose continuing and parking at the path end.
    #[test]
    fn a_burst_draws_only_what_flies_on() {
        let mut library = Library::load();
        // Fixture: keep recorded geometry, with a stationary burst at its terminal node.
        let mut stationary = library
            .records
            .iter()
            .find(|record| record.report.burst.is_some())
            .expect("the library demonstrates a burst")
            .report
            .clone();
        let end = stationary.path.last().expect("a recorded path");
        let burst = stationary.burst.as_mut().expect("the chosen burst");
        burst.speed_mps = 0.0;
        burst.point = end.point;
        burst.t = end.t;
        let plan = Plan::new(&stationary, &super::super::plan::tests::shapes(&stationary));
        library.records.push(super::super::plan::tests::Record {
            stem: "stationary-burst-fixture".to_owned(),
            report: stationary,
            plan: Arc::new(plan),
        });
        let (mut at_rest, mut flying) = (0, 0);
        for record in &library.records {
            let Some(burst) = &record.report.burst else {
                continue;
            };
            let plan = &record.plan;
            let name = record.stem.as_str();
            let flies_on = flies_on(&record.report);
            let last = *plan.line.points.last().unwrap();
            for kind in [CornerKind::Glass, plan.kind] {
                let pace = pace(plan, kind);
                let bursts = corner_of(plan, burst.t);
                let before = bursts - 1e-3;
                if before >= timeline::OPEN_S {
                    let drawn = shell_share(plan, before, false);
                    assert!(
                        same_share(drawn, Some(1.0)),
                        "{name}: {drawn:?} before the burst"
                    );
                }
                let samples = 16;
                for k in 0..=samples {
                    let c = bursts + (pace.duration - bursts) * k as f32 / samples as f32;
                    let shell = Playing::new(plan, c, false).shell();
                    let Some(share) = flies_on else {
                        assert!(
                            shell.is_none(),
                            "{name}: a shell drawn at {c} s, past its burst"
                        );
                        continue;
                    };
                    let pose = shell.unwrap_or_else(|| panic!("{name}: no nose piece at {c} s"));
                    let head = head_arc(plan, c, false);
                    assert!(
                        pose.translation.distance(plan.line.at(head)) < POSITION_TOL_M,
                        "{name}: the nose piece is off the line at {c} s"
                    );
                    let drawn = pose.scale.z / pose.scale.x;
                    assert!(
                        (drawn - share).abs() < 1e-5,
                        "{name}: the nose piece is {drawn} of the model, not {share}"
                    );
                }
                if flies_on.is_some() {
                    let parked = Playing::new(plan, pace.duration, false).shell();
                    let nose = parked.map_or(Vec3::INFINITY, |pose| pose.translation);
                    assert!(
                        nose.distance(last) < 1e-4,
                        "{name}: the nose piece parks {} m off the path's end",
                        nose.distance(last)
                    );
                }
            }
            match flies_on {
                None => at_rest += 1,
                Some(share) => {
                    assert!(share < 1.0, "{name}: the nose piece is the whole round");
                    if last.distance(Vec3::from(burst.point)) > shell_length(plan) {
                        flying += 1;
                    }
                }
            }
        }
        assert!(
            at_rest > 0 && flying > 0,
            "{at_rest} at rest, {flying} nose pieces flying on"
        );
    }

    /// The corner time at which record time `t` plays, from the test's own reading of the clock: the
    /// drawn span's start once the frame has opened, then [`timeline::REPLAY_SLOWDOWN`].
    fn corner_of(plan: &Plan, t: f32) -> f32 {
        timeline::OPEN_S + (t - plan.line.time_at(plan.start_arc)) * timeline::REPLAY_SLOWDOWN
    }

    /// A burst's pieces ride its field: each on a recorded direction
    /// ([`crate::damage_cam::Fragment::end`]) from the field's origin, through its recorded end, at
    /// the front the record gives — the burst's sideways speed over the record time since the field
    /// was thrown ([`crate::damage_cam::Burst::sideways_mps`]) — and never past the direction's
    /// drawn reach (`plan::Ray::reach`), where it
    /// stops and then shrinks away within [`PIECE_FADE_S`]; none before the burst, and every one
    /// gone by the settle, so the hold never freezes one mid-flight. A record's sideways speed
    /// differs from the round's carried speed (fixture data), so a piece run at the shell's pace
    /// fails, as does one run on past its end.
    #[test]
    fn a_bursts_pieces_ride_its_field_front() {
        let library = Library::load();
        let (mut fields, mut differ) = (0, 0);
        for record in &library.records {
            let Some((burst, field)) = record
                .report
                .burst
                .as_ref()
                .and_then(|burst| Some((burst, burst.field.as_ref()?)))
            else {
                continue;
            };
            let plan = &record.plan;
            let name = record.stem.as_str();
            let index = plan
                .burst
                .as_ref()
                .and_then(|b| b.cone)
                .expect("the field is drawn");
            let cone = &plan.cones[index];
            let origin = Vec3::from(field.origin);
            let thrown = corner_of(plan, field.t);
            let settle = pace(plan, plan.kind).settle;
            for ray in piece_rays(cone.rays.len()) {
                let piece = Piece {
                    cone: index,
                    ray,
                    cut: None,
                };
                let direction = cone.rays[ray].direction;
                let reach = cone.rays[ray].reach;
                let rides = |f: &crate::damage_cam::Fragment| {
                    let recorded = Vec3::from(f.end).distance(origin);
                    recorded <= reach + POSITION_TOL_M
                        && Vec3::from(f.end).distance(origin + direction * recorded)
                            < POSITION_TOL_M
                };
                assert!(
                    field.fragments.iter().any(rides),
                    "{name}: piece {ray} rides no recorded direction"
                );
                let pose = |c: f32| Playing::new(plan, c, false).piece_pose(&piece);
                assert!(
                    pose(thrown - 1e-3).is_none(),
                    "{name}: piece {ray} before the burst"
                );
                let stops = thrown + reach / burst.sideways_mps * timeline::REPLAY_SLOWDOWN;
                assert!(
                    stops + PIECE_FADE_S <= settle + 1e-4,
                    "{name}: piece {ray} outlasts the settle"
                );
                let samples = 32;
                let span = stops + PIECE_FADE_S + 0.1 - thrown;
                let mut drawn = 0;
                for k in 0..=samples {
                    let c = thrown + span * k as f32 / samples as f32;
                    let Some(pose) = pose(c) else {
                        assert!(
                            c >= stops + PIECE_FADE_S - 1e-4,
                            "{name}: piece {ray} hidden at {c} s, before it is gone"
                        );
                        continue;
                    };
                    assert!(
                        c < stops + PIECE_FADE_S + 1e-4,
                        "{name}: piece {ray} lingers"
                    );
                    let t = field.t + (c - thrown) / timeline::REPLAY_SLOWDOWN;
                    let front = burst.sideways_mps * (t - field.t);
                    let want = origin + direction * front.min(reach);
                    assert!(
                        pose.translation.distance(want) < POSITION_TOL_M,
                        "{name}: piece {ray} at {c} s stands {} m off the front",
                        pose.translation.distance(want)
                    );
                    assert!(
                        pose.translation.distance(origin) <= reach + POSITION_TOL_M,
                        "{name}: piece {ray} past its end"
                    );
                    drawn += 1;
                }
                assert!(
                    drawn > samples / 2,
                    "{name}: piece {ray} drawn {drawn} times"
                );
            }
            if (burst.sideways_mps - burst.speed_mps).abs() > 1.0 {
                differ += 1;
            }
            fields += 1;
        }
        assert!(
            fields > 0 && differ > 0,
            "{fields} burst fields, {differ} faster than the round"
        );
    }

    /// In the slice no piece is drawn on the eye's side of the plane, where the slice cuts the
    /// field away. A burst record the slice frames throws pieces to both sides of its plane
    /// (fixture data), so neither an ignored cut nor one that hides every piece passes.
    #[test]
    fn the_slice_cuts_a_bursts_pieces() {
        let library = Library::load();
        let (mut kept, mut cut) = (0, 0);
        for record in &library.records {
            let plan = &record.plan;
            let Some(index) = plan.burst.as_ref().and_then(|b| b.cone) else {
                continue;
            };
            let plane = slice_plane(plan);
            let thrown = cone_start(plan, index, false);
            for ray in piece_rays(plan.cones[index].rays.len()) {
                let whole = Piece {
                    cone: index,
                    ray,
                    cut: None,
                };
                let sliced = Piece {
                    cut: Some(plane),
                    ..whole
                };
                for k in 0..=16 {
                    let c = thrown + 0.05 * k as f32;
                    let playing = Playing::new(plan, c, false);
                    match (playing.piece_pose(&whole), playing.piece_pose(&sliced)) {
                        (Some(_), Some(pose)) => {
                            assert!(
                                !plane.takes(pose.translation),
                                "{}: piece {ray} on the eye's side",
                                record.stem
                            );
                            kept += 1;
                        }
                        (Some(_), None) => cut += 1,
                        (None, None) => {}
                        (None, Some(_)) => panic!("{}: the cut draws piece {ray}", record.stem),
                    }
                }
            }
        }
        assert!(kept > 0 && cut > 0, "{kept} kept, {cut} cut");
    }

    /// Under reduce motion a burst throws no piece at any time, and the shell shows what the burst
    /// leaves from the frame's opening on: the nose piece parked at the path's end, or nothing (as
    /// for any round that left).
    #[test]
    fn reduce_motion_draws_no_piece() {
        let library = Library::load();
        let mut bursts = 0;
        for record in &library.records {
            let plan = &record.plan;
            let Some(index) = plan.burst.as_ref().and_then(|b| b.cone) else {
                continue;
            };
            let name = record.stem.as_str();
            for kind in [CornerKind::Glass, plan.kind] {
                let pace = pace(plan, kind);
                let left = shell_share(plan, timeline::OPEN_S, true);
                let want = flies_on(&record.report).filter(|_| !plan.left());
                assert!(same_share(left, want), "{name}: {left:?}, not {want:?}");
                for k in 0..=32 {
                    let c = pace.duration * k as f32 / 32.0;
                    let playing = Playing::new(plan, c, true);
                    for ray in piece_rays(plan.cones[index].rays.len()) {
                        let piece = Piece {
                            cone: index,
                            ray,
                            cut: None,
                        };
                        assert!(
                            playing.piece_pose(&piece).is_none(),
                            "{name}: piece {ray} drawn at {c} s under reduce motion"
                        );
                    }
                }
            }
            bursts += 1;
        }
        assert!(bursts > 0, "a record bursts with a field");
    }

    /// A burst settles its corner even without a field (one below the pool quantum throws none):
    /// the hold never comes before the shell breaks up, so the x-ray, whose clock stops at the
    /// hold, never freezes the whole shell. Mutant: the settle counting a burst only through its
    /// field.
    #[test]
    fn a_burst_without_a_field_still_settles_the_corner() {
        let library = Library::load();
        let record = library
            .records
            .iter()
            .find(|record| record.plan.burst.is_some())
            .expect("the library holds a burst");
        let mut plan = Plan::new(
            &record.report,
            &TankShapes::met(library.tank, &record.report),
        );
        let kind = plan.kind;
        let last = pace(&plan, kind).settle;
        let burst = plan.burst.as_mut().unwrap();
        burst.cone = None;
        burst.t += last / timeline::REPLAY_SLOWDOWN + 1.0;
        let breakup = burst_start(&plan, plan.burst.as_ref().unwrap(), false);
        assert!(
            breakup > last,
            "fixture: the burst comes after everything else"
        );
        assert!(pace(&plan, kind).settle >= breakup);
    }

    /// The real [`rebuild`] throws a burst's pieces as an even subset of its field's directions, at
    /// most [`PIECES_MAX`], each hidden until played, all on one mesh and the stage's round
    /// material ([`shell_material`]): never a mesh or a material per piece. A field whose every
    /// direction ended where it was thrown (a round that burst at rest inside a plate) throws none.
    #[test]
    fn a_bursts_pieces_share_one_mesh_and_the_rounds_material() {
        let library = Library::load();
        let mut built = 0;
        for (index, record) in library.records.iter().enumerate() {
            let Some(cone) = record.plan.burst.as_ref().and_then(|b| b.cone) else {
                continue;
            };
            let count = record.plan.cones[cone].rays.len();
            let name = record.stem.as_str();
            let mut app = staged(&library, index, record.plan.kind);
            let world = app.world_mut();
            let round = world.resource::<Stage>().round_material.id();
            let mut pieces = world.query::<(
                &Piece,
                &Mesh3d,
                &MeshMaterial3d<StandardMaterial>,
                &Visibility,
            )>();
            let mut rays = Vec::new();
            let mut meshes = std::collections::HashSet::new();
            for (piece, mesh, material, visibility) in pieces.iter(world) {
                assert_eq!(material.0.id(), round, "{name}");
                assert_eq!(*visibility, Visibility::Hidden, "{name}");
                meshes.insert(mesh.0.id());
                rays.push(piece.ray);
            }
            rays.sort_unstable();
            assert_eq!(rays.len(), count.min(PIECES_MAX), "{name}");
            if count == 0 {
                continue;
            }
            assert_eq!(meshes.len(), 1, "{name}");
            let gaps: Vec<usize> = rays
                .windows(2)
                .map(|pair| pair[1] - pair[0])
                .chain([count - rays[rays.len() - 1] + rays[0]])
                .collect();
            let (lo, hi) = (gaps.iter().min().unwrap(), gaps.iter().max().unwrap());
            assert!(hi - lo <= 1, "{name}: uneven gaps {lo}..{hi}");
            built += 1;
        }
        assert!(built > 0, "a record bursts with a field");
    }

    /// The frames that look along the shot.
    const ALONG_SHOT: [CornerKind; 2] = [CornerKind::Glass, CornerKind::Damaged];
    /// A square field, stricter than any landscape corner, for the points every corner shape holds.
    const SQUARE: f32 = 1.0;
    /// Angle tolerance (deg) on the sightline's nudge: DERIVED, f32 rounding of a unit direction
    /// through two rotations is ~1e-5°.
    const NUDGE_TOL_DEG: f32 = 1.0e-2;

    /// Whether `p` lies inside the perspective frustum of the camera at `eye`, at `aspect`.
    fn in_view(eye: &Transform, projection: &Projection, p: Vec3, aspect: f32) -> bool {
        let Projection::Perspective(lens) = projection else {
            panic!("perspective");
        };
        let v = eye.compute_affine().inverse().transform_point3(p);
        let depth = -v.z;
        let tan = (0.5 * lens.fov).tan();
        depth > 0.0 && v.y.abs() <= depth * tan && v.x.abs() <= depth * tan * aspect
    }

    /// The eight corners of `(lo, hi)`.
    fn corners((lo, hi): (Vec3, Vec3)) -> [Vec3; 8] {
        std::array::from_fn(|k| {
            Vec3::new(
                if k & 1 == 0 { lo.x } else { hi.x },
                if k & 2 == 0 { lo.y } else { hi.y },
                if k & 4 == 0 { lo.z } else { hi.z },
            )
        })
    }

    /// The angle (deg) between `a` and `b`.
    fn angle_deg(a: Vec3, b: Vec3) -> f32 {
        a.normalize()
            .dot(b.normalize())
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    }

    /// A shot within 1° of straight down (the records' class, at least one) is seen from above the
    /// tank, the impact in the field, with no fallback to a heading it does not have.
    #[test]
    fn a_vertical_shot_is_seen_from_above() {
        let library = Library::load();
        let mut vertical = 0;
        for record in &library.records {
            let plan = &record.plan;
            let shot = plan.line.direction_at(plan.contact_arc - 1e-3);
            if angle_deg(shot, Vec3::NEG_Y) > 1.0 {
                continue;
            }
            let (_, hi) = plan.tank_bounds.expect("the tank asset has bounds");
            for kind in ALONG_SHOT {
                let (eye, projection) =
                    framing(plan, kind, 2.0, &Knobs::default(), &Stage::default());
                assert!(
                    eye.translation.is_finite() && eye.rotation.is_finite(),
                    "{}",
                    record.stem
                );
                assert!(
                    eye.translation.y > hi.y,
                    "{} {kind:?}: eye {}",
                    record.stem,
                    eye.translation
                );
                assert!(
                    in_view(&eye, &projection, plan.impact_point, SQUARE),
                    "{}",
                    record.stem
                );
            }
            vertical += 1;
        }
        assert!(vertical > 0, "a record shoots straight down");
    }

    /// The frames that orbit start on the shot line and turn about the vertical through the tank's
    /// bounds' centre at their rates: the Pen frames at [`timeline::ORBIT_DEG_S`] from the open, the
    /// Damaged frame at [`timeline::DRIFT_DEG_S`] from the record's hold ([`pace`]). Two seconds
    /// on, every record's eye has turned that far about the centre at its distance and height, the
    /// tank still in the field; under reduce motion it has not moved.
    #[test]
    fn the_shot_frames_orbit_the_tank_centre() {
        let library = Library::load();
        let elapsed = 2.0;
        for record in &library.records {
            let plan = &record.plan;
            let bounds = plan.tank_bounds.expect("the tank asset has bounds");
            let center = 0.5 * (bounds.0 + bounds.1);
            for (kind, rate, from) in [
                (CornerKind::Glass, timeline::ORBIT_DEG_S, 0.0),
                (
                    CornerKind::Damaged,
                    timeline::DRIFT_DEG_S,
                    pace(plan, CornerKind::Damaged).hold_from,
                ),
            ] {
                let at = |c: f32, reduce: bool| {
                    let knobs = Knobs {
                        reduce_motion: reduce,
                    };
                    framing(plan, kind, c, &knobs, &Stage::default())
                };
                let (start, _) = at(from, false);
                let (later, projection) = at(from + elapsed, false);
                let (a, b) = (start.translation - center, later.translation - center);
                let turned = Vec2::new(a.x, a.z)
                    .angle_to(Vec2::new(b.x, b.z))
                    .to_degrees()
                    .abs();
                let name = record.stem.as_str();
                assert!(
                    (turned - rate * elapsed).abs() < NUDGE_TOL_DEG,
                    "{name} {kind:?}: turned {turned}°"
                );
                assert!((a.length() - b.length()).abs() < POSITION_TOL_M, "{name}");
                assert!((a.y - b.y).abs() < POSITION_TOL_M, "{name}");
                for p in corners(bounds) {
                    assert!(in_view(&later, &projection, p, ASPECT), "{name} {kind:?}");
                }
                let (still, _) = at(from + elapsed, true);
                assert!(
                    still.translation.distance(start.translation) < POSITION_TOL_M,
                    "{name} {kind:?}"
                );
            }
        }
    }

    /// Tolerance on the box fit's edge ratio: DERIVED, well above the bisection's last step
    /// ([`FIT_STEPS`], ~2e-5 of the distance) and f32 rounding through the spun frame (~1e-6).
    const FIT_TOL: f32 = 1.0e-3;

    /// Frame `kind` of `plan` at the corner time that has turned it `spin_deg` from the shot line.
    fn spun(plan: &Plan, kind: CornerKind, spin_deg: f32) -> (Transform, Projection) {
        let c = match kind {
            CornerKind::Damaged => pace(plan, kind).hold_from + spin_deg / timeline::DRIFT_DEG_S,
            _ => spin_deg / timeline::ORBIT_DEG_S,
        };
        framing(plan, kind, c, &Knobs::default(), &Stage::default())
    }

    /// How far toward the field's edge `p` projects in the camera at `eye`, at the corner's
    /// aspect, up and across: 1 on the edge.
    fn edge_ratio(eye: &Transform, projection: &Projection, p: Vec3) -> Vec2 {
        let Projection::Perspective(lens) = projection else {
            panic!("perspective");
        };
        let v = eye.compute_affine().inverse().transform_point3(p);
        let depth = -v.z;
        assert!(depth > 0.0, "{p} behind the eye");
        let tan = (0.5 * lens.fov).tan();
        Vec2::new(
            v.y.abs() / (depth * tan),
            v.x.abs() / (depth * tan * ASPECT),
        )
    }

    /// Every record, in every frame that looks along the shot, through a full turn of its orbit,
    /// with the tank's box as recorded and stretched to three times its longer horizontal side
    /// (fixture data, so the horizontal field binds too): every corner of the box lies in the
    /// corner's field at every degree, the eye holds one distance from the box's centre at every
    /// degree (the frame does not breathe as it orbits), and the fit is tight, the box scaled by
    /// [`BOUNDS_MARGIN`] inside the field at every one of the fit's spins and on its edge at one of
    /// them. The stretched box reaches the horizontal edge for at least one record.
    #[test]
    fn the_shot_frames_fit_the_box_through_the_turn() {
        let library = Library::load();
        let step = 360 / ORBIT_SAMPLES;
        let mut across = 0;
        for record in &library.records {
            let (lo, hi) = record.plan.tank_bounds.expect("the tank asset has bounds");
            let (center, half) = (0.5 * (lo + hi), 0.5 * (hi - lo));
            let stretch = if half.x >= half.z {
                Vec3::new(3.0, 1.0, 1.0)
            } else {
                Vec3::new(1.0, 1.0, 3.0)
            };
            for (stretched, bounds) in [
                (false, (lo, hi)),
                (true, (center - half * stretch, center + half * stretch)),
            ] {
                let mut plan = Plan::new(
                    &record.report,
                    &TankShapes::met(library.tank, &record.report),
                );
                plan.tank_bounds = Some(bounds);
                let name = format!(
                    "{}{}",
                    record.stem,
                    if stretched { " stretched" } else { "" }
                );
                for kind in ALONG_SHOT {
                    let mut widest = Vec2::ZERO;
                    let open = spun(&plan, kind, 0.0).0.translation.distance(center);
                    for deg in 0..360 {
                        let (eye, projection) = spun(&plan, kind, deg as f32);
                        let distance = eye.translation.distance(center);
                        assert!(
                            (distance - open).abs() < POSITION_TOL_M,
                            "{name} {kind:?} at {deg}°: {distance} m against {open} m"
                        );
                        for p in corners(bounds) {
                            assert!(
                                in_view(&eye, &projection, p, ASPECT),
                                "{name} {kind:?} at {deg}°: {p} is out of frame"
                            );
                        }
                        if deg % step != 0 {
                            continue;
                        }
                        for p in corners(bounds) {
                            let scaled = center + BOUNDS_MARGIN * (p - center);
                            widest = widest.max(edge_ratio(&eye, &projection, scaled));
                        }
                    }
                    assert!(
                        (widest.max_element() - 1.0).abs() < FIT_TOL,
                        "{name} {kind:?}: the scaled box reaches {widest} of the field"
                    );
                    if stretched && (widest.y - 1.0).abs() < FIT_TOL {
                        across += 1;
                    }
                }
            }
        }
        assert!(across > 0, "no stretched box reaches the horizontal edge");
    }

    /// The real [`animate`] solves the along-shot distance once per record, never per frame:
    /// through its frames the stage keeps that distance, so the eye does not breathe.
    #[test]
    fn the_shot_fit_is_solved_once_per_record() {
        let index = 0;
        let library = Library::load();
        let mut app = staged(&library, index, CornerKind::Glass);
        let (lo, hi) = app.world().resource::<Exhibits>().0[index]
            .plan
            .tank_bounds
            .expect("the tank asset has bounds");
        let center = 0.5 * (lo + hi);
        animated(&mut app);
        let frame = |app: &mut App, kind: CornerKind, c: f32| {
            {
                let mut corner = app.world_mut().resource_mut::<Corner>();
                let showing = corner.showing.as_mut().expect("a frame on show");
                (showing.kind, showing.c) = (kind, c);
            }
            app.update();
            let world = app.world_mut();
            let eye = world
                .query_filtered::<&Transform, With<StageCamera>>()
                .single(world)
                .expect("the inset camera")
                .translation;
            let stage = world.resource::<Stage>();
            let fit = stage.shot_fit.expect("animate stores a fit");
            assert!(
                (eye.distance(center) - fit.distance).abs() < POSITION_TOL_M,
                "{kind:?} at {c}: the eye stands {} m off, the fit {} m",
                eye.distance(center),
                fit.distance
            );
            stage.shot_solves
        };
        for step in 0..30 {
            let kind = if step < 20 {
                CornerKind::Glass
            } else {
                CornerKind::Damaged
            };
            assert_eq!(frame(&mut app, kind, 0.2 * step as f32), 1, "frame {step}");
        }
    }

    /// The real [`animate`] after [`rebuild`] on a [`staged`] app, with what it reads beside the
    /// stage: the knobs, the inset camera and the round's model.
    fn animated(app: &mut App) {
        app.insert_resource(Knobs::default())
            .add_systems(Update, animate.after(rebuild));
        app.world_mut().spawn((
            Camera::default(),
            Transform::IDENTITY,
            Projection::Perspective(PerspectiveProjection::default()),
            StageCamera,
        ));
        app.world_mut()
            .spawn((Transform::IDENTITY, Visibility::Hidden, StageShell));
    }

    /// [`animated`], the frame on show at `plan`'s hold in `kind`.
    fn held(app: &mut App, plan: &Plan, kind: CornerKind) {
        animated(app);
        let mut corner = app.world_mut().resource_mut::<Corner>();
        corner.showing.as_mut().expect("a frame on show").c = pace(plan, kind).hold_from;
    }

    /// The stage over record `index` in frame `kind`, built by the real [`rebuild`] once, on a tank
    /// whose model never lands: what is drawn of it is the tank viewer's to lay. `library` is loaded
    /// once by the caller.
    fn staged(library: &Library, index: usize, kind: CornerKind) -> App {
        staged_on(library, index, kind, super::super::Surface::Corner)
    }

    /// [`staged`] on `surface`: the corner, or the world as the kill cam's lesson draws it.
    fn staged_on(
        library: &Library,
        index: usize,
        kind: CornerKind,
        surface: super::super::Surface,
    ) -> App {
        let mut app = App::new();
        app.add_plugins(TaskPoolPlugin::default());
        let mut exhibits = library.exhibits();
        if kind == CornerKind::Slice {
            let report = &library.records[index].report;
            let shapes = TankShapes::met(library.tank, report);
            let shown = &mut exhibits.0[index];
            let cut = Cut::begin(library.tank, &shown.plan, &report.stance, &shapes);
            shown.cut = Some(cut);
        }
        let world = app.world_mut();
        let root = world.spawn(Transform::IDENTITY).id();
        let hull = world.spawn((Transform::IDENTITY, ChildOf(root))).id();
        let view = StageView::standing_in(library.tank.share(), root, Some(hull));
        // A strong handle of its own, so a piece drawn with any other material is told apart.
        let mut standard = Assets::<StandardMaterial>::default();
        let round_material = standard.add(StandardMaterial::default());
        app.insert_resource(exhibits)
            .insert_resource(Corner {
                showing: Some(super::super::Showing {
                    record: index,
                    turn: 0,
                    kind,
                    c: 0.0,
                    opacity: 1.0,
                    scale: 1.0,
                    remaining: 1.0,
                    surface,
                }),
                fading: None,
            })
            .insert_resource(Stage {
                round_material,
                ..default()
            })
            .insert_resource(view)
            .insert_resource(Assets::<Mesh>::default())
            .insert_resource(Assets::<GlowMaterial>::default())
            .insert_resource(Assets::<FieldsMaterial>::default())
            .insert_resource(standard)
            .insert_resource(Assets::<Image>::default())
            .insert_resource(PictureDetail {
                corner: Some(DETAIL),
                world: Some(DETAIL),
                xray: None,
            })
            .add_systems(Update, rebuild);
        super::super::picture::jobs(&mut app);
        app.update();
        app
    }

    /// What of the struck tank `app`'s stage shows: its own drawing's scope, and its damage model.
    fn tank_on(app: &App) -> (Option<VisualScope>, Option<DrawnAsMet>) {
        let world = app.world();
        let root = world.resource::<StageView>().root;
        (world.get(root).copied(), world.get(root).cloned())
    }

    /// Every frame but a bounce's shows the struck tank as its damage model and not as it is built,
    /// each of its components as the record leaves it, whole where the record names none; the slice
    /// alone is cut. The viewer takes what is not red for whole. A bounce after another frame shows
    /// the tank as it is built again. Fixture: every record as its shooter has it, naming only what
    /// the shot took HP from. Mutants: the components of the record alone; both drawings; the frame
    /// before left standing.
    #[test]
    fn every_frame_but_a_bounce_shows_the_damage_model() {
        let mut reports = super::super::plan::tests::records();
        for (_, report) in &mut reports {
            let doses = &report.doses;
            (report.components).retain(|named| doses.iter().any(|dose| dose.volume == named.name));
        }
        let library = Library::of(reports);
        let volumes = library.tank.sheet().volumes.iter();
        let components: Vec<_> = volumes
            .filter(|(_, volume)| matches!(volume, VolumeSpec::Component(_)))
            .map(|(name, _)| name)
            .collect();
        let (mut whole, mut reduced, mut out) = (0, 0, 0);
        for (index, record) in library.records.iter().enumerate() {
            let plan = &record.plan;
            for kind in [CornerKind::Glass, CornerKind::Damaged, CornerKind::Slice] {
                let at = format!("{} {kind:?}", record.stem);
                let mut app = staged(&library, index, kind);
                held(&mut app, plan, kind);
                app.update();
                let (scope, met) = tank_on(&app);
                assert_eq!(scope, Some(VisualScope::DORMANT_PROXY), "{at}");
                let met = met.unwrap_or_else(|| panic!("{at}: no damage model"));
                assert_eq!(met.scope, VisualScope::PEN_CAM_STAGE, "{at}");
                assert_eq!(met.cut.is_some(), kind == CornerKind::Slice, "{at}");
                for &name in &components {
                    let named = plan.boxes.iter().find(|b| b.name == *name);
                    let want =
                        named.map_or(Standing::Whole, |b| Standing::of(b.lost, b.pool_lost()));
                    match met.standings.get(name) {
                        Some(&stands) => assert_eq!(stands, want, "{at}: {name}"),
                        None => assert_eq!(kind, CornerKind::Slice, "{at}: {name} is left out"),
                    }
                    match want {
                        Standing::Whole => whole += 1,
                        Standing::Reduced(_) => reduced += 1,
                        Standing::Out => out += 1,
                    }
                }
                let mut corner = app.world_mut().resource_mut::<Corner>();
                let showing = corner.showing.as_mut().expect("a frame on show");
                (showing.kind, showing.turn) = (CornerKind::Ricochet, 1);
                app.update();
                let (scope, met) = tank_on(&app);
                assert_eq!(
                    scope,
                    Some(VisualScope::PEN_CAM_STAGE),
                    "{at}, then a bounce"
                );
                assert!(met.is_none(), "{at}, then a bounce");
            }
        }
        assert!(
            whole > 0 && reduced > 0 && out > 0,
            "{whole} whole, {reduced} reduced, {out} out of action"
        );
    }

    /// A slice leaves out each component that stands before its plane and no other: the viewer sees the
    /// chord. Fixture: every record, cut. Mutants: nothing left out; the other side.
    #[test]
    fn a_slice_leaves_out_what_stands_before_its_plane() {
        let library = Library::load();
        bevy::tasks::AsyncComputeTaskPool::get_or_init(Default::default);
        let (mut before, mut behind) = (0, 0);
        for record in &library.records {
            let (tank, report, name) = (library.tank, &record.report, &record.stem);
            let shapes = TankShapes::met(tank, report);
            let plane = slice_plane(&record.plan);
            let left_out = Cut::begin(tank, &record.plan, &report.stance, &shapes).away;
            for (part, shape) in shapes.iter() {
                let mut sides = shape.positions.iter().map(|&at| plane.takes(at));
                if sides.clone().all(|taken| taken) {
                    assert!(left_out.contains(part), "{name}: {part} hides the chord");
                    before += 1;
                } else if !sides.any(|taken| taken) {
                    assert!(!left_out.contains(part), "{name}: {part} hides nothing");
                    behind += 1;
                }
            }
        }
        assert!(before > 0 && behind > 0, "{before} before, {behind} behind");
    }

    /// Every record's fields as the real [`rebuild`] and [`animate`] draw them at the record's hold,
    /// in every frame, the corner's and the kill cam's lesson on the world alike: one volume,
    /// blended, on a box that holds every field out to its longest reach, reading the record's
    /// depth pictures from the one atlas the stage draws ([`ViewPictures::drawn`]); its bands
    /// parted at the struck tank's thresholds and coloured from the band law alone, the knockout
    /// band the brighter, each band at one opacity, its edge over one
    /// window, across every record, so the colour says the band of the fields' summed intensity
    /// and nothing else. Outside the slice the volume is uncut; in the slice it is cut by the
    /// slice plane. At least one record throws a field in each. A box short of a field's reach clips that field's far side; a
    /// volume per field draws an overlap twice, in neither field's band.
    #[test]
    fn the_fields_are_one_volume_in_their_bands() {
        use super::super::potency::Band;
        let library = Library::load();
        let (mut looked, mut sliced) = (0, 0);
        let mut opacities: Vec<Vec3> = Vec::new();
        let potency = (library.tank.crew_face())
            .map(super::super::potency::Potency::of_crew_face)
            .expect("the struck tank has crew");
        let luminance = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let colour = |band: Band| LinearRgba::from(band.colour()).to_vec3();
        let (knockout, reduced) = (colour(Band::Knockout), colour(Band::Reduced));
        assert!(luminance(reduced) < luminance(knockout));
        for (index, record) in library.records.iter().enumerate() {
            let kind = record.plan.kind;
            if record.plan.cones.is_empty() || kind == CornerKind::Ricochet {
                continue;
            }
            for (kind, surface) in [
                (kind, super::super::Surface::Corner),
                (CornerKind::Glass, super::super::Surface::World),
            ] {
                let mut app = staged_on(&library, index, kind, surface);
                held(&mut app, &record.plan, kind);
                app.update();
                app.world().resource::<PictureJobs>().submit_all();
                app.update();
                let world = app.world_mut();
                let drawn: Vec<(Handle<Mesh>, Transform, Handle<FieldsMaterial>)> = world
                    .query_filtered::<(&Mesh3d, &Transform, &MeshMaterial3d<FieldsMaterial>), With<FieldVolume>>()
                    .iter(world)
                    .map(|(mesh, pose, m)| (mesh.0.clone(), *pose, m.0.clone()))
                    .collect();
                assert_eq!(drawn.len(), 1, "{} {surface:?}", record.stem);
                let slice = kind == CornerKind::Slice;
                let cut = slice.then(|| slice_plane(&record.plan));
                let (pictures, atlas) = world
                    .resource::<Stage>()
                    .pictures
                    .drawn()
                    .cloned()
                    .expect("the record's pictures, written");
                assert_eq!(
                    pictures.fields.len(),
                    record
                        .plan
                        .cones
                        .len()
                        .min(super::super::picture::PICTURE_FIELDS),
                    "{}",
                    record.stem
                );
                let volumes = world.resource::<Assets<FieldsMaterial>>();
                let meshes = world.resource::<Assets<Mesh>>();
                let images = world.resource::<Assets<Image>>();
                for (mesh, pose, handle) in &drawn {
                    use bevy::camera::primitives::MeshAabb;
                    let aabb = meshes.get(mesh).and_then(|m| m.get_aabb()).unwrap();
                    let (lo, hi) = (
                        pose.transform_point(Vec3::from(aabb.min())),
                        pose.transform_point(Vec3::from(aabb.max())),
                    );
                    for &index in &pictures.indices {
                        let cone = &record.plan.cones[index];
                        let reach = Vec3::splat(cone.max_reach());
                        assert!(
                            (cone.origin - reach).cmpge(lo - 1e-4).all()
                                && (cone.origin + reach).cmple(hi + 1e-4).all(),
                            "{}: a field reaches past its volume's box",
                            record.stem
                        );
                    }
                    let m = volumes.get(handle).unwrap();
                    let read = m
                        .pictures
                        .as_ref()
                        .filter(|read| **read == atlas)
                        .and_then(|atlas| images.get(atlas));
                    assert!(
                        read.is_some_and(|image| image.size() == pictures.size
                            && image.texture_descriptor.format
                                == bevy::render::render_resource::TextureFormat::R32Float),
                        "{} {surface:?}: the volume reads another atlas",
                        record.stem
                    );
                    assert_eq!(m.params.bands, potency.lanes(), "{}", record.stem);
                    assert_eq!(m.params.knockout.truncate(), knockout, "{}", record.stem);
                    assert_eq!(m.params.reduced.truncate(), reduced, "{}", record.stem);
                    let want = fields::volume(&potency, cut).params;
                    assert_eq!(m.params.volume.w, want.volume.w, "{}", record.stem);
                    assert_eq!(m.params.plane, want.plane, "{}", record.stem);
                    opacities.push(Vec3::new(
                        m.params.knockout.w,
                        m.params.reduced.w,
                        m.params.volume.x,
                    ));
                    if slice {
                        sliced += 1;
                    } else {
                        looked += 1;
                    }
                }
            }
        }
        assert!(
            looked > 0 && sliced > 0,
            "{looked} fields through the glass, {sliced} sliced"
        );
        assert!(
            opacities.iter().all(|o| *o == opacities[0]),
            "a volume's opacities or edge window vary across the records: {opacities:?}"
        );
    }

    /// The fields wait for their pictures: until the atlas's job is submitted
    /// ([`PictureJobs::rendered`]) the real [`animate`] at a record's hold keeps the volume hidden;
    /// once it is submitted the volume shows with its fields. Before the render world writes it the
    /// atlas holds nothing, and a view drawing the fields from it then fails here. Fixture: the
    /// first record that throws a field, in the glass.
    #[test]
    fn the_fields_wait_for_their_pictures() {
        let library = Library::load();
        let (index, record) = library
            .records
            .iter()
            .enumerate()
            .find(|(_, r)| !r.plan.cones.is_empty() && r.plan.kind != CornerKind::Ricochet)
            .expect("a record throws a field");
        let kind = CornerKind::Glass;
        let mut app = staged(&library, index, kind);
        held(&mut app, &record.plan, kind);
        let read = |app: &mut App| {
            let world = app.world_mut();
            let mut volumes = world.query_filtered::<
                (&Visibility, &MeshMaterial3d<FieldsMaterial>),
                With<FieldVolume>,
            >();
            let (visibility, volume) = volumes.single(world).expect("one volume");
            let stored = world.resource::<Assets<FieldsMaterial>>();
            let fields = stored.get(&volume.0).expect("its material").params.volume.z;
            (*visibility != Visibility::Hidden, fields > 0.0)
        };
        app.update();
        assert_eq!(read(&mut app), (false, false), "an unsubmitted atlas");
        app.world().resource::<PictureJobs>().submit_all();
        app.update();
        assert_eq!(read(&mut app), (true, true), "a submitted one");
    }

    /// The fields keep all of their colour until everything has arrived, and in the hold, where every
    /// view rests, only the look's share. The viewer relies on the first to see the bands and on the
    /// second to see what the fields reached. Mutants: a thinning while a front still runs; none.
    #[test]
    fn the_fields_thin_once_the_hit_has_played() {
        let library = Library::load();
        let plans = library.records.iter().map(|record| &*record.plan);
        let mut thinned = 0;
        for plan in plans.filter(|plan| field_box(plan, CornerKind::Glass).is_some()) {
            let keep = |c: f32| Playing::new(plan, c, false).fields_keep();
            for index in 0..plan.cones.len() {
                let run = plan.cones[index].run_time(plan.cones[index].max_reach());
                let reached = cone_start(plan, index, false) + run * timeline::REPLAY_SLOWDOWN;
                assert!(keep(reached) > 1.0 - 1.0e-3);
            }
            let hold = keep(pace(plan, CornerKind::Glass).hold_from);
            assert!((hold - fields_keep()).abs() < 1.0e-3, "{hold}");
            thinned += 1;
        }
        assert!(thinned > 0 && fields_keep() < 1.0);
    }

    /// A stand-in for a round's mesh: with tangents, which no other mesh a stage test draws has.
    fn round_mesh() -> Mesh {
        Mesh::from(Cuboid::new(0.1, 0.1, 0.3))
            .with_generated_tangents()
            .expect("a cuboid has what tangents are made from")
    }

    /// A stand-in for the round's model beside `app`'s stage, down a node under the shell as a glTF
    /// instance has it. Fixture mesh ([`round_mesh`]).
    fn with_round(app: &mut App) {
        let world = app.world_mut();
        let mesh = world.resource_mut::<Assets<Mesh>>().add(round_mesh());
        let mut standard = world.resource_mut::<Assets<StandardMaterial>>();
        let material = standard.add(StandardMaterial::default());
        let shell = world.spawn((Transform::IDENTITY, StageShell)).id();
        world.spawn((Mesh3d(mesh), MeshMaterial3d(material), ChildOf(shell)));
    }

    /// Everything the real [`rebuild`] draws, over every record in each frame the corner shows it in
    /// and in the kill cam's lesson, the round's model with it, is among what the warm-up's `draw`
    /// makes: the same view and kind of lens, vertex layout, material, blend and key. The player
    /// relies on it ([`super::super::warm`]). Fixture: [`round_mesh`] stands in for the round's, a
    /// default material for the glb's own. Which meshes `draw` is given of the real glbs is not held
    /// here, nor the tank's damage model (`crate::headless_test::warm_up`).
    #[test]
    fn everything_the_stage_draws_is_in_the_warm_up() {
        use std::collections::HashSet;

        use super::super::Surface;
        use super::super::warm::{self, View};

        let library = with_prior_damage();
        let warm = warm::tests::warmed(&Mesh::from(Cuboid::default()), &round_mesh());
        let mut materials = HashSet::new();
        let shown = [
            (Surface::Corner, CornerKind::Glass),
            (Surface::Corner, CornerKind::Slice),
            (Surface::Corner, CornerKind::Ricochet),
            (Surface::Corner, CornerKind::Damaged),
            (Surface::World, CornerKind::Glass),
        ];
        for (index, record) in library.records.iter().enumerate() {
            for (surface, kind) in shown {
                // The verdict's own frames stand only over a record of that verdict.
                if matches!(kind, CornerKind::Slice | CornerKind::Ricochet)
                    && record.plan.verdict.map(CornerKind::of) != Some(kind)
                {
                    continue;
                }
                let mut app = staged_on(&library, index, kind, surface);
                with_round(&mut app);
                let world = app.world_mut();
                let (view, lens) = match surface {
                    Surface::World => (View::Player, Projection::default()),
                    Surface::Corner => {
                        let stage = world.resource::<Stage>();
                        let (_, lens) = framing(&record.plan, kind, 0.0, &Knobs::default(), stage);
                        (View::Inset, lens)
                    }
                };
                let drawn = warm::tests::drawn::<()>(world, view, &lens);
                let cold: Vec<_> = drawn.difference(&warm).collect();
                assert!(
                    cold.is_empty(),
                    "{} {kind:?} on {surface:?}: cold: {cold:?}",
                    record.stem
                );
                materials.extend(drawn.iter().map(|(_, _, pipeline)| pipeline.material));
            }
        }
        assert_eq!(
            materials.len(),
            3,
            "the glow, the fields and the glb's own: {materials:?}"
        );
    }

    /// Fixture data: the recorded scenarios with every component's pool doubled, so each stood at
    /// half its pool before the shot, and the first component no dose names left with no hit
    /// points at the shot, lost before it. No recorded scenario carries damage from before its
    /// shot.
    fn with_prior_damage() -> Library {
        let reports = super::super::plan::tests::records()
            .into_iter()
            .map(|(stem, mut report)| {
                for component in &mut report.components {
                    component.count *= 2;
                }
                let undosed = report
                    .components
                    .iter()
                    .position(|component| !report.doses.iter().any(|d| d.volume == component.name));
                if let Some(index) = undosed {
                    report.components[index].held = 0;
                }
                (stem, report)
            })
            .collect();
        Library::of(reports)
    }

    /// A component the shot took HP from, and that had lost some before it, reads its share
    /// before the shot from the first frame until the picture reaches it, never less from then
    /// on, and its state after the shot once its fill completes (damage before the shot: fixture
    /// data). One this shot empties stands reduced, short of whole, until then and out of action from
    /// that moment on. Every viewer relies on it: a fill that rises from nothing shows a reduced
    /// component untouched until it is struck, and out of action from the start hides how far the
    /// shot took it.
    #[test]
    fn a_struck_component_rises_from_its_state_before_the_shot() {
        let library = with_prior_damage();
        let (mut rose, mut emptied) = (0, 0);
        for record in &library.records {
            let plan = &*record.plan;
            let settle = pace(plan, plan.kind).settle;
            for b in plan.boxes.iter().filter(|b| b.struck()) {
                let name = format!("{} {}", record.stem, b.name);
                let before = Standing::Reduced(b.pool_lost_before());
                let start = box_start(plan, b, false);
                let at = |c: f32| standing(b, Playing::new(plan, c, false).rise(b));
                for c in [0.0, 0.5 * start, start] {
                    assert_eq!(at(c), before, "{name} at {c}, reached at {start}");
                }
                let mut last = before;
                for k in 1..16 {
                    let c = start + timeline::BOX_FILL_S * k as f32 / 16.0;
                    let now = at(c);
                    assert!(
                        matches!(now, Standing::Reduced(share) if share < 1.0)
                            && now.fill() >= last.fill(),
                        "{name} at {c}: {now:?} after {last:?}"
                    );
                    last = now;
                }
                let after = Standing::of(b.lost, b.pool_lost());
                for c in [start + timeline::BOX_FILL_S, settle] {
                    assert_eq!(at(c), after, "{name} at {c}");
                }
                rose += 1;
                emptied += usize::from(b.lost);
            }
        }
        assert!(
            rose > emptied && emptied > 0,
            "{rose} rose, {emptied} emptied"
        );
    }

    /// The on-screen speed (m per corner-second) of cone `index`'s front, read across the middle
    /// of its run.
    fn front_speed(plan: &Plan, index: usize) -> f32 {
        let start = cone_start(plan, index, false);
        let cone = &plan.cones[index];
        let run = cone.run_time(cone.max_reach()) * timeline::REPLAY_SLOWDOWN;
        let (a, b) = (start + 0.25 * run, start + 0.75 * run);
        (front_radius(plan, index, b) - front_radius(plan, index, a)) / (b - a)
    }

    /// For a spall cone thrown at record time `t`: the record's speed (m/s) on the path leg
    /// leaving the node nearest `t` in time. No outgoing timed leg gives the declared instantaneous
    /// front. Read off raw path times, independently of the planned cone.
    fn exit_speed(report: &PenetrationReport, t: f32) -> f32 {
        let path = &report.path;
        let gap = |i: usize| (path[i].t - t).abs();
        let at = (0..path.len())
            .min_by(|&a, &b| gap(a).total_cmp(&gap(b)))
            .expect("a recorded path");
        let speed = |a: &crate::damage_cam::PathPoint, b: &crate::damage_cam::PathPoint| {
            Vec3::from(a.point).distance(Vec3::from(b.point)) / (b.t - a.t)
        };
        // The record may end at this node; without an outgoing speed the front is instantaneous.
        path[at + 1..]
            .iter()
            .find(|next| Vec3::from(next.point).distance(Vec3::from(path[at].point)) > 1e-6)
            .map_or(0.0, |next| speed(&path[at], next))
    }

    /// The game's damage-model front uses its own event time and exit speed, or is instantaneous
    /// without an outgoing timed leg. A controlled folded path separates exit, contact and holding
    /// speeds; the library checks every current record, including stationary fronts.
    #[test]
    fn each_front_runs_at_its_own_speed() {
        // The game's damage-model source oracle comes from raw fixture marks, independently of
        // the record's event time and the plan's node selection. A nearest-leg writer throws
        // this cone on the earlier reflected leg and fails before any consistency comparison.
        let (folded, source_time, exit) = crate::damage_cam::record::tests::folded_cone_record();
        let folded_plan = Plan::new(&folded, &TankShapes::default());
        assert!(
            folded.spall[0].t >= source_time,
            "a cone cannot precede its source crossing"
        );
        let shown = front_speed(&folded_plan, 0);
        let scaled = exit / timeline::REPLAY_SLOWDOWN;
        assert!(
            (shown - scaled).abs() <= 1e-3 * scaled,
            "the folded fixture's front follows its source's {exit} m/s exit"
        );
        let mut inside = folded.clone();
        inside.spall[0].t = 0.25 * source_time + 0.75 * folded.spall[0].t;
        let inside_plan = Plan::new(&inside, &TankShapes::default());
        assert!((front_speed(&inside_plan, 0) - exit / timeline::REPLAY_SLOWDOWN).abs() < 1e-3);
        let library = Library::load();
        for record in &library.records {
            let (plan, report) = (&record.plan, &record.report);
            let name = record.stem.as_str();
            for (index, cone) in plan.cones.iter().enumerate() {
                let start = cone_start(plan, index, false);
                assert!(front_radius(plan, index, start - 0.01) < 0.0, "{name}");
                let want = match report.spall.get(index) {
                    Some(c) => {
                        assert_eq!(cone.t, c.t, "{name} cone {index}");
                        exit_speed(report, c.t)
                    }
                    None => {
                        let b = report
                            .burst
                            .as_ref()
                            .expect("a cone past the spall is the burst's");
                        assert_eq!(cone.t, b.t, "{name} burst");
                        b.sideways_mps
                    }
                };
                if !want.is_finite() || want <= 0.0 {
                    assert_eq!(
                        front_radius(plan, index, start),
                        cone.max_reach(),
                        "{name}: no outgoing timed leg"
                    );
                    continue;
                }
                assert!(front_radius(plan, index, start).abs() < 1e-5, "{name}");
                if cone.max_reach() <= 0.0 {
                    continue;
                }
                let shown = front_speed(plan, index);
                let scaled = want / timeline::REPLAY_SLOWDOWN;
                assert!(
                    (shown - scaled).abs() <= 1e-3 * scaled,
                    "{name} cone {index}: {shown} m per corner-s for {want} m/s"
                );
            }
            for b in &plan.boxes {
                if let Some(Reach::Cone { cone, distance }) = b.reached_at {
                    let at = box_start(plan, b, false);
                    let field = &plan.cones[cone];
                    let radius = front_radius(plan, cone, at);
                    if field.speed.is_finite() && field.speed > 0.0 {
                        assert!((radius - distance).abs() < 1e-3, "{name}: {}", b.name);
                    } else {
                        assert!(
                            radius >= distance,
                            "{name}: {} is reached by the instantaneous front",
                            b.name
                        );
                        assert_eq!(at, cone_start(plan, cone, false));
                    }
                }
            }
        }
    }

    /// The game's damage-model fill starts at the earliest recorded arrival.
    /// A generic fixture's later-listed front overtakes its first front and the line, so choosing
    /// list order or preferring the line fails independently of the shipped demo outcomes.
    #[test]
    fn each_component_fills_from_its_earliest_arrival() {
        // Fixture times, distances and doses; no tank geometry supplies a pass condition.
        let (mut fixture, _, _) = crate::damage_cam::record::tests::folded_cone_record();
        let name = "fixture box";
        let unit = crate::ballistics::POOL_UNITS_PER_HP;
        fixture.components = vec![crate::damage_cam::ComponentState {
            name: name.into(),
            role: crate::damage_cam::Role::Module,
            count: 10,
            held: 10 * unit,
        }];
        fixture.doses = vec![crate::damage_cam::BoxDose {
            volume: name.into(),
            line: 1.0,
            field: 1.0,
            taken: unit,
            shown_taken: None,
            entered: Some(fixture.path.last().unwrap().point),
        }];
        let mut early = fixture.spall[0].clone();
        early.fragments[0].hits = vec![crate::damage_cam::FragmentHit {
            volume: name.into(),
            damage: 1.0,
        }];
        let origin = Vec3::from(early.origin);
        early.fragments[0].end = (origin + Vec3::NEG_Y).into();
        let mut later = early.clone();
        later.t += 0.001;
        later.fragments[0].end = (origin + Vec3::NEG_Y * 0.1).into();
        fixture.spall = vec![early, later];
        let fixture_plan = Plan::new(&fixture, &TankShapes::default());
        let library = Library::load();
        let (mut later_field, mut front_first) = (0, 0);
        let cases = std::iter::once(("controlled arrivals", &fixture_plan, &fixture)).chain(
            library
                .records
                .iter()
                .map(|r| (r.stem.as_str(), r.plan.as_ref(), &r.report)),
        );
        for (name, plan, report) in cases {
            for b in &plan.boxes {
                let Some(dose) = report.doses.iter().find(|d| d.volume == b.name) else {
                    continue;
                };
                let by_line = dose.entered.filter(|_| dose.line > 0.0).map(|entered| {
                    let arc = plan.line.arc_of(Vec3::from(entered));
                    time_at_arc(plan, arc, false)
                });
                let by_field: Vec<f32> = report
                    .fields()
                    .enumerate()
                    .filter_map(|(index, field)| {
                        let origin = Vec3::from(field.origin);
                        let dosed = |fragment: &&crate::damage_cam::Fragment| {
                            fragment
                                .hits
                                .iter()
                                .any(|hit| hit.volume == b.name && hit.damage > 0.0)
                        };
                        let reach = field
                            .fragments
                            .iter()
                            .filter(dosed)
                            .map(|fragment| Vec3::from(fragment.end).distance(origin))
                            .reduce(f32::min)?;
                        let run = plan.cones[index].run_time(reach);
                        let from = cone_start(plan, index, false);
                        Some(from + run * timeline::REPLAY_SLOWDOWN)
                    })
                    .collect();
                let first_front = by_field.iter().copied().reduce(f32::min);
                let Some(earliest) = by_line.into_iter().chain(first_front).reduce(f32::min) else {
                    continue;
                };
                let start = box_start(plan, b, false);
                assert!(
                    (start - earliest).abs() < 1e-4,
                    "{name} {}: fills at {start}, reached at {earliest}",
                    b.name
                );
                if by_field
                    .first()
                    .is_some_and(|&listed| listed > earliest + 1e-3)
                    && by_line.is_none_or(|line| line > earliest + 1e-3)
                {
                    later_field += 1;
                }
                if let (Some(line), Some(front)) = (by_line, first_front)
                    && front < line - 1e-3
                {
                    front_first += 1;
                }
            }
        }
        assert!(
            later_field > 0,
            "a later-listed field reaches a component first"
        );
        assert!(
            front_first > 0,
            "a front reaches a component before the nose"
        );
    }

    /// The approach is a diagram choice, so its length never paces the record: cutting a record's
    /// approach to a quarter and to three quarters of the drawn lead moves when its fields are
    /// thrown, but not how each front grows from then nor when each dosed component's fill starts
    /// after it. Any line-length term in the pace fails here.
    #[test]
    fn the_approach_paces_no_front() {
        let library = Library::load();
        let mut compared = 0;
        for record in &library.records {
            let base = &record.plan;
            if base.cones.is_empty() {
                continue;
            }
            let report = &record.report;
            let name = record.stem.as_str();
            assert_eq!(
                report.path[1].t, 0.0,
                "{name}: contact is the path's second node"
            );
            let contact = Vec3::from(report.path[1].point);
            let approach = contact - Vec3::from(report.path[0].point);
            let speed = approach.length() / (report.path[1].t - report.path[0].t);
            let lead = base.reach(crate::vfx::diagram().lead_m);
            let cut = |share: f32| {
                let mut report = report.clone();
                let l = share * lead;
                let from = contact - approach.normalize() * l;
                report.path[0].point = from.to_array();
                report.path[0].t = -l / speed;
                report.origin = from.to_array();
                Plan::new(&report, &TankShapes::met(library.tank, &report))
            };
            let (short, long) = (cut(0.25), cut(0.75));
            let from = |plan: &Plan, i: usize| cone_start(plan, i, false);
            assert!(
                from(&long, 0) - from(&short, 0) > 0.05,
                "{name}: a longer approach throws later"
            );
            for index in 0..base.cones.len() {
                for k in 0..=16 {
                    let x = 0.05 * k as f32;
                    let a = front_radius(&short, index, from(&short, index) + x);
                    let b = front_radius(&long, index, from(&long, index) + x);
                    assert!(
                        (a - b).abs() < 1e-3,
                        "{name} cone {index} at +{x}: {a} vs {b}"
                    );
                }
            }
            for (bs, bl) in short.boxes.iter().zip(&long.boxes) {
                if let Some(Reach::Cone { cone, .. }) = bs.reached_at {
                    let after =
                        |plan: &Plan, b: &BoxPlan| box_start(plan, b, false) - from(plan, cone);
                    let (a, b) = (after(&short, bs), after(&long, bl));
                    assert!((a - b).abs() < 1e-3, "{name} {}: {a} vs {b}", bs.name);
                }
            }
            compared += 1;
        }
        assert!(compared > 0, "a record throws a field");
    }

    /// A record's corner runs no shorter than its frame's minimum and holds its full hold beat and
    /// close after every element has arrived: `hold_from >= settle`, `duration >= settle + hold +
    /// close`. The hold key and the corner's end in the game and the x-ray read these.
    /// Both regimes occur: a record that settles late runs past the minimum, and the x-ray's
    /// record-less plan settles early and runs the minimum, so neither a fixed length nor a dropped
    /// minimum passes.
    #[test]
    fn the_corner_holds_after_the_record_settles() {
        let library = Library::load();
        let bare = Plan::bare(&TankShapes::default(), Vec::new());
        let plans = library
            .records
            .iter()
            .map(|r| (r.stem.as_str(), &*r.plan))
            .chain([("bare", &bare)]);
        let (mut late, mut early) = (0, 0);
        for (name, plan) in plans {
            for kind in [
                CornerKind::Glass,
                CornerKind::Slice,
                CornerKind::Ricochet,
                CornerKind::Damaged,
            ] {
                let pace = pace(plan, kind);
                let eps = 1e-5;
                assert!(pace.settle >= pace.travel_end, "{name} {kind:?}");
                assert!(pace.hold_from >= pace.settle - eps, "{name} {kind:?}");
                assert!(
                    pace.hold_from >= kind.min_hold_from() - eps,
                    "{name} {kind:?}"
                );
                assert!(
                    pace.duration >= kind.min_duration() - eps,
                    "{name} {kind:?}"
                );
                assert!(
                    pace.duration >= pace.settle + kind.hold_s() + timeline::CLOSE_S - eps,
                    "{name} {kind:?}"
                );
                if pace.duration > kind.min_duration() + eps {
                    late += 1;
                } else if pace.settle < kind.min_hold_from() {
                    early += 1;
                }
            }
        }
        assert!(late > 0 && early > 0, "late {late}, early {early}");
    }
}
