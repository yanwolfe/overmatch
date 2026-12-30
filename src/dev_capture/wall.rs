//! The capture's wall cue, in the game's environment destruction (game state only): on the first
//! frame at or after each shot's app second, a shipped round is fired square at a house wall or a
//! bare charge is set off against the foot of it, and the camera stands in front of that wall.
//!
//! The capture plan's `wall` ([`super::plan::Wall`]), on the offline root
//! ([`offline_wall_plugin`]); each shot goes off at its own second, all at one wall. The dedicated
//! server mounts the same cue from the same plan file ([`server_wall_plugin`]): it fires and draws
//! nothing, and logs the camera its capture clients hold as a plan fragment (a `frames.camera`
//! value), so every peer frames the one break the server made. The plan names the house, one of the
//! map's constructions, and the wall is its breakable element of the largest volume (the lowest
//! element on a tie). A round is fired out along the pier's outward normal at the chunk nearest the
//! pier's centre; `assets/dev/capture-wall.ron` owns the staging distances (m). A charge sits on the
//! pier's outer face near its foot, its energy its named burst core's chemical energy per kilogram
//! times its mass, with no casing.
//!
//! When the plan's `frames.camera` places the camera (a pose or a follow), the cue leaves the
//! camera to it.
//!
//! A PREVIEW BESIDE THE HOUSE. The plan's `wall.preview` places shipped constructions (a trunk,
//! say) beside the cue's house on the offline root alone ([`place_preview`]), dev only: the
//! shipped map never places them, and the wall stays the house's. A round with an `aim` is fired
//! at a point the plan names in a named construction's own frame, arriving along the plan's
//! direction, so a shot is chosen by data and never by the kind of element it meets.

use bevy::prelude::*;

use super::plan::{PlanError, Wall};
use crate::ballistics::FireShell;
use crate::construction::breakage::{Breakage, Charge as ConstructionCharge};
use crate::construction::fracture::Blast;
use crate::scatter::MapInstance;
use crate::substances::SubstanceRegistry;

/// The game's damage model: a resolved wall cue, constructed at plan admission.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    /// Boxed: a fired round carries its whole muzzle emission.
    Round(Box<crate::rounds::Round>),
    Charge(Charge),
}

/// The game's damage model: a complete bare charge whose derived quantities fit simulation units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Charge {
    mass: f32,
    blast: Blast,
}

#[derive(Debug)]
pub(super) enum CueError {
    Round(super::RoundCueError),
    Core(crate::substances::SubstanceError),
    NoBurst { core: String },
    Mass { kg: f32 },
    Derived { kg: f32, quantity: &'static str },
}

impl std::fmt::Display for CueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Round(error) => error.fmt(f),
            Self::Core(error) => write!(
                f,
                "wall.shots.core: {error}; name a materials.ron row with burst facts"
            ),
            Self::NoBurst { core } => write!(
                f,
                "wall.shots.core: {core:?} states no burst facts; name a materials.ron row that does"
            ),
            Self::Mass { kg } => write!(
                f,
                "wall.shots.kg: {kg} is not finite and positive; supply a finite positive mass"
            ),
            Self::Derived { kg, quantity } => write!(
                f,
                "wall.shots.kg: {kg} kg produces {quantity} outside finite positive simulation units; reduce kg for overflow or increase it for underflow"
            ),
        }
    }
}

impl What {
    pub(super) fn round(key: &str, mode: u8) -> Result<Self, CueError> {
        let round = super::resolve_round(key, mode, "wall.shots").map_err(CueError::Round)?;
        Ok(Self::Round(Box::new(round)))
    }

    pub(super) fn charge(kg: f32, name: &str) -> Result<Self, CueError> {
        if !(kg.is_finite() && kg > 0.0) {
            return Err(CueError::Mass { kg });
        }
        let core = SubstanceRegistry::shipped_static()
            .get(name)
            .map_err(CueError::Core)?
            .burst()
            .ok_or_else(|| CueError::NoBurst { core: name.into() })?;
        let radius = (3.0 * kg / (4.0 * std::f32::consts::PI * core.density as f32)).cbrt();
        let energy = kg * core.chemical_energy as f32;
        // The game's damage model: bare products expand at the burst law's no-casing speed, K sqrt(2).
        let products = crate::ballistics::burst::products_momentum(
            kg,
            core.speed_constant as f32 * std::f32::consts::SQRT_2,
        );
        for (quantity, value) in [
            ("radius", radius),
            ("energy", energy),
            ("products momentum", products),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err(CueError::Derived { kg, quantity });
            }
        }
        Ok(Self::Charge(Charge {
            mass: kg,
            blast: Blast::of(energy, radius, products),
        }))
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Staging {
    round_standoff_m: crate::provenance::Sourced<f32>,
    camera_out_m: crate::provenance::Sourced<f32>,
    camera_up_m: crate::provenance::Sourced<f32>,
    inside_inset_m: crate::provenance::Sourced<f32>,
    charge_height_m: crate::provenance::Sourced<f32>,
}

fn staging() -> &'static Staging {
    static STAGING: std::sync::LazyLock<Staging> = std::sync::LazyLock::new(|| {
        crate::provenance::shipped("assets/dev/capture-wall.ron", || {
            let staging: Staging = ron::from_str(include_str!("../../assets/dev/capture-wall.ron"))
                .map_err(|error| error.to_string())?;
            for (field, value) in [
                ("round_standoff_m", staging.round_standoff_m.0),
                ("camera_out_m", staging.camera_out_m.0),
                ("camera_up_m", staging.camera_up_m.0),
                ("inside_inset_m", staging.inside_inset_m.0),
                ("charge_height_m", staging.charge_height_m.0),
            ] {
                if !(value.is_finite() && value > 0.0) {
                    return Err(format!(
                        "{field}: supply a finite positive distance in metres"
                    ));
                }
            }
            Ok(staging)
        })
        .unwrap_or_else(|error| panic!("assets/dev/capture-wall.ron: {error}"))
    });
    &STAGING
}

/// The plan's wall; its shots in order, each with its second, where it strikes and whether it went
/// off ([`take_aim`]); the framing once a preview or the wall gives it.
#[derive(Resource)]
pub(super) struct Cue {
    wall: Wall,
    shots: Vec<(What, f32, Strike, bool)>,
    camera: Option<Transform>,
}

/// Where a shot strikes, world: square to the face that `outward` leaves, a round at `aim` and a
/// charge over `foot`.
#[derive(Clone, Copy)]
struct Strike {
    outward: Dir3,
    aim: Vec3,
    foot: Vec3,
}

/// Every construction a root spawned, by the id its map or the plan's preview gives it.
type Constructions<'w, 's> =
    Query<'w, 's, (&'static MapInstance, &'static Transform, &'static Breakage)>;

pub(crate) fn offline_wall_plugin(app: &mut App) {
    let Some(cue) = cue_from_plan() else {
        return;
    };
    let placed = super::plan()
        .and_then(|plan| plan.frames.as_ref())
        .is_some_and(|frames| frames.camera != super::plan::Camera::Player);
    install(app, cue, placed);
}

pub(super) fn install(app: &mut App, cue: Cue, placed: bool) {
    app.insert_resource(cue)
        .insert_resource(crate::camera::CameraCaptive(true))
        .add_systems(PostStartup, (check_names, place_preview, take_aim).chain())
        .add_systems(Update, fire_on_cue.in_set(super::clock::Cues));
    if !placed {
        app.add_systems(
            PostUpdate,
            hold_camera.in_set(crate::camera::CaptiveCameraPlaced),
        );
    }
}

/// The dedicated server's cue (module doc): it fires, and its clients frame the wall.
pub(crate) fn server_wall_plugin(app: &mut App) {
    if let Some(cue) = cue_from_plan() {
        install_server(app, cue);
    }
}

pub(super) fn install_server(app: &mut App, cue: Cue) {
    super::clock::install(app, &super::Anchor::Startup);
    app.insert_resource(cue)
        .add_systems(PostStartup, (check_names, take_aim).chain())
        .add_systems(Update, fire_on_cue.in_set(super::clock::Cues));
}

fn cue_from_plan() -> Option<Cue> {
    let wall = super::plan()?.wall.as_ref()?;
    Some(cue_for(wall))
}

pub(super) fn cue_for(wall: &Wall) -> Cue {
    staging();
    info!("capture: game's environment destruction wall cue {wall:?}");
    Cue {
        wall: wall.clone(),
        shots: Vec::new(), // take_aim fills them before Update can fire one.
        camera: None,
    }
}

/// Where the camera stands and what it looks at, the middle of the aim point and foot; [`staging`]
/// owns its offsets (m).
fn framing(Strike { outward, aim, foot }: Strike) -> (Vec3, Vec3) {
    let look = (aim + foot) / 2.0;
    let eye = look + outward * staging().camera_out_m.0 + Vec3::Y * staging().camera_up_m.0;
    (eye, look)
}

/// Logs the pose at `eye` looking at `look` as the plan fragment a capture client holds
/// ([`super::plan::Camera::Pose`]).
fn log_pose(what: &str, eye: Vec3, look: Vec3) {
    info!(
        "capture: wall {what} — camera: Pose(eye: ({:?}, {:?}, {:?}), look: ({:?}, {:?}, {:?})),",
        eye.x, eye.y, eye.z, look.x, look.y, look.z
    );
}

/// The wall (module doc): the strike on its pier's outer face, and a point inset past the
/// construction's middle from the pier, at the aim's height, world. `None` when no element breaks.
fn the_wall((root, breakage): (&Transform, &Breakage)) -> Option<(Strike, Vec3)> {
    let kind = &breakage.kind;
    let layout = &kind.layout;
    let (lo, hi) = kind.bounds();
    let middle = (lo + hi) / 2.0;
    // An element's chunks tile it, so their volumes sum to its own.
    let volume = |e: usize| -> f32 {
        let [first, end] = kind.asset.elements[e].chunks;
        kind.asset.chunks[first as usize..end as usize]
            .iter()
            .map(|chunk| chunk.volume_m3)
            .sum()
    };
    let e = (0..kind.asset.elements.len())
        .filter(|&e| layout.elements[e].is_some())
        .max_by(|&a, &b| volume(a).total_cmp(&volume(b)).then(b.cmp(&a)))?;
    let block = &layout.element_blocks[e];
    let centre = block.center();
    let outward = kind.asset.elements[e].outward(middle);
    let outer = block
        .points
        .iter()
        .map(|p| p.dot(outward))
        .fold(f32::NEG_INFINITY, f32::max);
    let on_face = |p: Vec3| p + outward * (outer - p.dot(outward));
    let aim = layout
        .chunks_of(e)
        .map(|c| Vec3::from_array(kind.asset.chunks[layout.chunks[c] as usize].centroid))
        .min_by(|a, b| a.distance(centre).total_cmp(&b.distance(centre)))?;
    let foot = Vec3::new(centre.x, block.min.y.max(0.0), centre.z);
    let world = |p: Vec3| root.translation + root.rotation * p;
    let inside = Vec3::new(middle.x, aim.y, middle.z) - outward * staging().inside_inset_m.0;
    let strike = Strike {
        outward: Dir3::new(root.rotation * outward)
            .expect("certified construction geometry has a finite nonzero wall normal"),
        aim: world(on_face(aim)),
        foot: world(on_face(foot)),
    };
    Some((strike, world(inside)))
}

/// Refuses, before anything is placed or fired, a plan whose house or aims name no construction.
fn check_names(cue: Res<Cue>, map: Res<crate::map::MapManifest>) {
    cue.wall
        .validate_targets(&map)
        .unwrap_or_else(|error| super::plan::refuse(PlanError::Field(error)));
}

/// The construction spawned as `name`: its pose and breakable state.
fn named<'a>(
    constructions: &'a Constructions,
    name: &str,
) -> Option<(&'a Transform, &'a Breakage)> {
    constructions
        .iter()
        .find(|(identity, ..)| identity.id == name)
        .map(|(_, root, breakage)| (root, breakage))
}

/// The construction the plan names for its house, which [`check_names`] found on the map.
fn the_house<'a>(constructions: &'a Constructions, wall: &Wall) -> (&'a Transform, &'a Breakage) {
    named(constructions, &wall.house).expect("every root spawns its map's constructions at Startup")
}

/// Works out, before any frame, where every shot strikes, since a construction stands where it was
/// spawned; frames the wall unless a preview framed itself, and logs that pose. Refuses a house
/// with nothing to shoot at, and an aim at a preview this root does not place.
fn take_aim(constructions: Constructions, mut cue: ResMut<Cue>) {
    let Cue {
        wall,
        shots,
        camera,
    } = &mut *cue;
    let house = the_house(&constructions, wall);
    let (at_wall, inside) = the_wall(house).unwrap_or_else(|| {
        super::plan::refuse(PlanError::Field(format!(
            "wall.house: no element of {:?} breaks; name a construction that has one",
            wall.house
        )))
    });
    *shots = wall
        .shots
        .iter()
        .map(|shot| {
            let strike = shot.aim.as_ref().map_or(at_wall, |aim| {
                let (root, _) = aim.instance.as_ref().map_or(house, |name| {
                    named(&constructions, name).unwrap_or_else(|| {
                        super::plan::refuse(PlanError::Field(format!(
                            "wall.shots.aim.instance: {name:?} is not placed by this root; use offline mode for wall.preview targets or name a map construction"
                        )))
                    })
                });
                let at = root.translation + root.rotation * Vec3::from(aim.at);
                Strike {
                    outward: -(root.rotation * aim.toward),
                    aim: at,
                    foot: at,
                }
            });
            (shot.what.clone(), shot.at, strike, false)
        })
        .collect();
    if camera.is_none() {
        let (eye, look) = framing(at_wall);
        log_pose("outside", eye, look);
        log_pose("inside", inside, look);
        *camera = Some(Transform::from_translation(eye).looking_at(look, Vec3::Y));
    }
}

/// Fires each shot on the first frame at or after its second.
fn fire_on_cue(time: Res<Time>, mut cue: ResMut<Cue>, mut commands: Commands) {
    let now = time.elapsed_secs();
    for (what, _, strike, fired) in cue
        .shots
        .iter_mut()
        .filter(|(_, at, _, fired)| !*fired && now >= *at)
    {
        *fired = true;
        shoot(what, *strike, &mut commands);
    }
}

/// Stand the plan's preview constructions beside the cue's house (module doc), each on the ground at
/// its own XZ as the map stands its own (the height grid there), drawn with the material the map's own
/// of its kind wear where the root draws, at unit scale, and frame them with the preview's camera.
/// Refuses a plan that previews a kind with a surface of its own on a map that places none of it,
/// which loads neither.
///
/// # Panics
///
/// When a preview asset is not a shipped construction the map's load gate admits: the plan names one.
fn place_preview(
    mut cue: ResMut<Cue>,
    constructions: Constructions,
    placed: Query<&MapInstance>,
    grid: Res<crate::terrain_grid::HeightGrid>,
    look: Option<Res<crate::construction::view::Look>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let Some(preview) = &cue.wall.preview else {
        return; // The plan asks for no preview.
    };
    let (house, _) = the_house(&constructions, &cue.wall);
    let assets: std::collections::BTreeSet<&str> = preview
        .place
        .iter()
        .map(|placed| placed.asset.as_str())
        .collect();
    let root = crate::assets::asset_root();
    let library = crate::construction::ConstructionLibrary::load(&root, assets);
    if look.is_some() {
        library.dress(&root);
    }
    let first = placed
        .iter()
        .map(|identity| identity.ordinal + 1)
        .max()
        .expect("the map places the house");
    for (ordinal, placed) in (first..).zip(&preview.place) {
        let kind = library
            .get(&placed.asset)
            .expect("the preview library loaded every preview asset");
        if let Some(look) = &look
            && let Some(brings) = kind.dressing().brings()
            && !look.own.contains_key(brings)
        {
            super::plan::refuse(PlanError::Field(format!(
                "wall.preview {}: this map loads no {:?} for {:?}; preview it on a map that places one",
                placed.id, brings.bark, placed.asset
            )));
        }
        let (x, z) = placed.offset;
        let mut at = house.translation + house.rotation * Vec3::new(x, 0.0, z);
        at.y = grid.height_at(at.x, at.z);
        let pose = Isometry3d::new(
            at,
            house.rotation * Quat::from_rotation_y(placed.yaw_deg.to_radians()),
        );
        let identity = MapInstance {
            id: placed.id.clone(),
            ordinal,
        };
        let root = crate::construction::spawn(
            &mut commands,
            kind,
            identity,
            pose,
            crate::construction::breakage::Site::Terrain(&grid, pose),
        );
        if let Some(look) = &look {
            commands.spawn((
                ChildOf(root),
                Transform::IDENTITY,
                Mesh3d(meshes.add(crate::construction::view::mesh(kind))),
                MeshMaterial3d(look.worn_by(kind).clone()),
                crate::render_cost::CasterClass::Construction,
                crate::construction::view::View,
            ));
        }
        info!(
            "capture: wall preview {} ({}) stands at {:?}",
            placed.id, placed.asset, pose.translation
        );
    }
    let world = |p: (f32, f32, f32)| house.translation + house.rotation * Vec3::from(p);
    let (eye, look) = (world(preview.eye), world(preview.look));
    log_pose("preview", eye, look);
    cue.camera = Some(Transform::from_translation(eye).looking_at(look, Vec3::Y));
}

/// Fire `what`: a round square to the face, a charge against its foot.
fn shoot(what: &What, Strike { outward, aim, foot }: Strike, commands: &mut Commands) {
    match what {
        What::Round(round) => {
            let along = -outward;
            let origin = aim - along * staging().round_standoff_m.0;
            commands.trigger(FireShell::of_round(
                round,
                origin,
                origin,
                along,
                crate::spec::FireMechanism::Single,
                true,
                None,
                None,
            ));
            info!("capture: wall round from {origin:?} at {aim:?}");
        }
        &What::Charge(Charge { mass, blast }) => {
            let at = foot + Vec3::Y * staging().charge_height_m.0 + outward * blast.radius;
            commands.trigger(ConstructionCharge { at, blast });
            info!(
                "capture: wall charge of {mass} kg ({:.0} J) at {at:?}",
                blast.energy
            );
        }
    }
}

/// Hold the player's camera on the wall.
fn hold_camera(
    cue: Res<Cue>,
    mut cameras: Query<
        &mut Transform,
        (
            With<crate::view::PlayerView>,
            Without<crate::tank::Controlled>,
        ),
    >,
) {
    let pose = (cue.camera).expect("`take_aim` frames the wall at PostStartup");
    for mut camera in &mut cameras {
        *camera = pose;
    }
}

/// Capture plugins require the shipped staging file to carry valid sourced distances;
/// a missing field, invalid magnitude or Fixture provenance must refuse this load.
#[cfg(test)]
#[test]
fn shipped_staging_passes_capture_admission() {
    staging();
}
