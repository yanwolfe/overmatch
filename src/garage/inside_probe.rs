//! THROWAWAY, never merged: what a tank's drawn inside costs in the Garage (#488), and what the room
//! itself costs. `OVERMATCH_INSIDE=<directory>` names a directory with `plan.json` and one
//! `<tank>.<year>.json/.bin` pack per tank; without it nothing is mounted.
//!
//! The plan's arms are shown in turn, each for `dwell` seconds, the whole list `cycles` times. Each
//! arm writes a row with its span on `Time<Real>`, the clock of `SPIKE_FRAME_COST`'s rows, so the
//! frames of an arm are told by time.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::Lightmap;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use serde::Deserialize;

use super::Garage;
use super::building::Standing;
use super::eye::{Eye, EyeCamera};
use super::stand::OnStand;
use super::yard::{RainMaterial, YardMaterial};
use crate::battle_mode::Lineup;
use crate::flow::Flow;
use crate::kind::Kind;
use crate::render_policy::VisualScope;

#[derive(Deserialize)]
struct Plan {
    dwell: f64,
    cycles: usize,
    /// Take a picture in the middle of each arm of the first cycle.
    pictures: bool,
    arms: Vec<Arm>,
}

#[derive(Deserialize, Clone)]
struct Arm {
    name: String,
    tank: String,
    /// `closed`, `open`, `nocrew` or `glass`.
    state: String,
    /// `loose`, `parts` or `groups`.
    form: String,
    /// Whether the inside casts shadows.
    shadow: bool,
    /// What of the room is left out.
    without: Vec<String>,
    /// From where to where, in the tank's own frame (metres); the Garage's opening view if absent.
    eye: Option<([f32; 3], [f32; 3])>,
    /// Or a place on the Garage's walk, in the room's file's terms.
    walk: Option<(f32, f32, f32)>,
}

#[derive(Deserialize)]
struct Pack {
    glass: HashSet<String>,
    hide: HashSet<String>,
    stay: HashSet<String>,
    forms: HashMap<String, Vec<Piece>>,
}

#[derive(Deserialize)]
struct Piece {
    group: String,
    v: usize,
    i: usize,
    pos: usize,
    nor: usize,
    vc: Option<usize>,
    idx: usize,
    inst: Vec<[f32; 16]>,
    col: [f32; 3],
}

struct Ready {
    group: String,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    places: Vec<Transform>,
}

#[derive(Resource)]
struct Probe {
    directory: PathBuf,
    plan: Plan,
    packs: HashMap<String, [HashSet<String>; 3]>,
    ready: BTreeMap<(String, String), Vec<Ready>>,
    glass: Handle<StandardMaterial>,
    plain: Handle<StandardMaterial>,
    bloom: Option<Bloom>,
    rows: std::fs::File,
    opened: Option<f64>,
    /// The arm to show next, counted over all cycles.
    next: usize,
    /// When the arm on show was dressed.
    since: Option<f64>,
    /// When the stand first showed the tank the next arm asks for.
    landed: Option<f64>,
    pictured: bool,
}

/// Spawned for an arm, gone with it.
#[derive(Component)]
struct Dressing;

/// Hidden for an arm; what it was.
#[derive(Component)]
struct Was(Visibility);

#[derive(Component)]
struct Wore(Handle<StandardMaterial>);

pub(super) fn plugin(app: &mut App) {
    let Some(directory) = std::env::var_os("OVERMATCH_INSIDE").map(PathBuf::from) else {
        return;
    };
    let text = std::fs::read_to_string(directory.join("plan.json")).expect("inside_probe: plan");
    let plan: Plan = serde_json::from_str(&text).expect("inside_probe: plan");
    let rows = std::fs::File::create(directory.join("arms.jsonl")).expect("inside_probe: rows");
    info!(
        "inside_probe: {} arms, {} cycles",
        plan.arms.len(),
        plan.cycles
    );
    app.insert_resource(Loading {
        directory,
        plan: Some(plan),
        rows: Some(rows),
    })
    .add_systems(Startup, load)
    .add_systems(
        Update,
        (turn, aim)
            .chain()
            .run_if(in_state(Flow::Lobby))
            .run_if(resource_exists::<Probe>),
    );
}

#[derive(Resource)]
struct Loading {
    directory: PathBuf,
    plan: Option<Plan>,
    rows: Option<std::fs::File>,
}

fn floats(bin: &[u8], at: usize, count: usize) -> Vec<f32> {
    bin[at..at + count * 4]
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect()
}

fn load(
    mut loading: ResMut<Loading>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let plan = loading.plan.take().expect("loaded once");
    let mut packs = HashMap::new();
    let mut ready = BTreeMap::new();
    let tanks: HashSet<String> = plan.arms.iter().map(|arm| arm.tank.clone()).collect();
    for tank in tanks {
        let file = loading.directory.join(tank.replace('/', "."));
        let read = |ending: &str| {
            let mut name = file.clone().into_os_string();
            name.push(ending);
            std::fs::read(&name).unwrap_or_else(|error| panic!("inside_probe: {name:?}: {error}"))
        };
        let pack: Pack = serde_json::from_slice(&read(".json")).expect("inside_probe: pack");
        let bin = read(".bin");
        for (form, pieces) in &pack.forms {
            let made = pieces.iter().map(|piece| {
                let triples = |at| {
                    floats(&bin, at, piece.v * 3)
                        .chunks_exact(3)
                        .map(|p| [p[0], p[1], p[2]])
                        .collect::<Vec<[f32; 3]>>()
                };
                let indices = bin[piece.idx..piece.idx + piece.i * 4]
                    .chunks_exact(4)
                    .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    .collect();
                let mut mesh = Mesh::new(
                    PrimitiveTopology::TriangleList,
                    RenderAssetUsages::default(),
                )
                .with_inserted_indices(Indices::U32(indices))
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, triples(piece.nor))
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, triples(piece.pos));
                if let Some(at) = piece.vc {
                    let colours: Vec<[f32; 4]> = floats(&bin, at, piece.v * 4)
                        .chunks_exact(4)
                        .map(|c| [c[0], c[1], c[2], c[3]])
                        .collect();
                    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
                }
                let [r, g, b] = piece.col;
                Ready {
                    group: piece.group.clone(),
                    mesh: meshes.add(mesh),
                    material: materials.add(StandardMaterial {
                        base_color: Color::linear_rgb(r, g, b),
                        perceptual_roughness: 0.6,
                        ..default()
                    }),
                    places: (piece.inst.iter())
                        .map(|m| Transform::from_matrix(Mat4::from_cols_array(m)))
                        .collect(),
                }
            });
            ready.insert((tank.clone(), form.clone()), made.collect::<Vec<Ready>>());
        }
        packs.insert(tank, [pack.glass, pack.hide, pack.stay]);
    }
    commands.insert_resource(Probe {
        directory: loading.directory.clone(),
        plan,
        packs,
        ready,
        glass: materials.add(StandardMaterial {
            base_color: Color::linear_rgba(0.004, 0.0045, 0.005, 0.08),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
        plain: materials.add(StandardMaterial {
            base_color: Color::linear_rgb(0.3, 0.3, 0.3),
            perceptual_roughness: 0.9,
            ..default()
        }),
        bloom: None,
        rows: loading.rows.take().expect("loaded once"),
        opened: None,
        next: 0,
        since: None,
        landed: None,
        pictured: false,
    });
}

type Stands<'w, 's> = Query<'w, 's, (Entity, &'static Kind), With<OnStand>>;

#[expect(
    clippy::too_many_arguments,
    reason = "a throwaway probe that touches everything"
)]
fn turn(
    real: Res<Time<Real>>,
    lineup: Res<Lineup>,
    mut probe: ResMut<Probe>,
    mut garage: ResMut<Garage>,
    stands: Stands,
    children: Query<&Children>,
    names: Query<&Name>,
    parents: Query<&ChildOf>,
    drawn: Query<(&Mesh3d, &Visibility)>,
    dressing: Query<Entity, With<Dressing>>,
    undone: (
        Query<(Entity, &Was)>,
        Query<(Entity, &Wore)>,
        Query<(Entity, Option<&Bloom>, &RenderTarget), With<EyeCamera>>,
    ),
    room: (
        Query<
            (
                Entity,
                Option<&MeshMaterial3d<StandardMaterial>>,
                Has<MeshMaterial3d<YardMaterial>>,
                Has<MeshMaterial3d<RainMaterial>>,
                Has<Lightmap>,
            ),
            With<Standing>,
        >,
        Query<Entity, (With<Node>, Without<ChildOf>)>,
    ),
    mut lamps: Query<(Entity, &mut SpotLight)>,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
) {
    let now = real.elapsed_secs_f64();
    let probe = &mut *probe;
    let opened = *probe.opened.get_or_insert(now);
    if now - opened < 5.0 {
        return;
    }
    let count = probe.plan.arms.len();
    if let Some(since) = probe.since {
        let shown = probe.next - 1;
        if probe.plan.pictures
            && shown < count
            && !probe.pictured
            && now - since > probe.plan.dwell * 0.6
        {
            probe.pictured = true;
            let name = format!("{}.png", probe.plan.arms[shown].name);
            for (_, _, target) in &undone.2 {
                commands
                    .spawn(Screenshot(target.clone()))
                    .observe(save_to_disk(probe.directory.join(&name)));
            }
        }
        if now - since < probe.plan.dwell {
            return;
        }
        let arm = &probe.plan.arms[shown % count];
        let row = serde_json::json!({
            "arm": arm.name, "cycle": shown / count, "from": since, "to": now,
            "tank": arm.tank, "eye": arm.eye, "walk": arm.walk,
        });
        writeln!(probe.rows, "{row}").expect("inside_probe: rows");
        probe.since = None;
        if probe.next == count * probe.plan.cycles {
            info!("inside_probe: done");
            exit.write(AppExit::Success);
            return;
        }
    }
    if probe.next == count * probe.plan.cycles {
        return;
    }
    let arm = probe.plan.arms[probe.next % count].clone();
    if garage.tank().id().to_string() != arm.tank {
        let kind = (lineup.kinds())
            .find(|kind| kind.id().to_string() == arm.tank)
            .unwrap_or_else(|| panic!("inside_probe: {} is not in the lineup", arm.tank));
        garage.pick(kind);
        probe.landed = None;
        return;
    }
    let stand = (stands.iter())
        .find(|(root, kind)| {
            kind.id().to_string() == arm.tank
                && children
                    .iter_descendants(*root)
                    .filter(|e| drawn.contains(*e))
                    .count()
                    > 100
        })
        .map(|(root, _)| root);
    let Some(stand) = stand else {
        probe.landed = None;
        return;
    };
    // The scene has landed; let its materials and belts settle.
    if now - *probe.landed.get_or_insert(now) < 0.5 {
        return;
    }

    // Undress what the last arm left.
    for entity in &dressing {
        commands.entity(entity).despawn();
    }
    for (entity, was) in &undone.0 {
        commands.entity(entity).insert(was.0).remove::<Was>();
    }
    for (entity, wore) in &undone.1 {
        commands
            .entity(entity)
            .insert(MeshMaterial3d(wore.0.clone()))
            .remove::<Wore>();
    }
    let before: HashMap<Entity, Visibility> = (undone.0.iter())
        .map(|(entity, was)| (entity, was.0))
        .collect();
    let seen = |entity: Entity, now: Visibility| before.get(&entity).copied().unwrap_or(now);

    // Dress the tank.
    let without = |what: &str| arm.without.iter().any(|left_out| left_out == what);
    if arm.state != "closed" {
        let lists = &probe.packs[&arm.tank];
        for entity in children.iter_descendants(stand) {
            let Ok((mesh, visibility)) = drawn.get(entity) else {
                continue;
            };
            let was = seen(entity, *visibility);
            if dressing.contains(entity) || was == Visibility::Hidden {
                continue;
            }
            let named = std::iter::once(entity)
                .chain(parents.iter_ancestors(entity).take_while(|up| *up != stand))
                .filter_map(|up| names.get(up).ok())
                .find_map(|name| lists.iter().position(|list| list.contains(name.as_str())));
            let glassy = match named {
                Some(0) => true,
                Some(1) => false,
                _ => continue, // It stays as it is, or stands in for a part.
            };
            commands
                .entity(entity)
                .insert((Was(was), Visibility::Hidden));
            if glassy {
                commands.spawn((
                    Dressing,
                    ChildOf(entity),
                    Mesh3d(mesh.0.clone()),
                    MeshMaterial3d(probe.glass.clone()),
                    VisualScope::GARAGE_SHADOWLESS,
                    Transform::IDENTITY,
                    Visibility::Visible,
                ));
            }
        }
        let scope = if arm.shadow {
            VisualScope::GARAGE_SOLID
        } else {
            VisualScope::GARAGE_SHADOWLESS
        };
        let holder = commands
            .spawn((
                Dressing,
                ChildOf(stand),
                Transform::IDENTITY,
                Visibility::Visible,
                scope,
            ))
            .id();
        for piece in &probe.ready[&(arm.tank.clone(), arm.form.clone())] {
            if arm.state == "nocrew" && piece.group == "crew" {
                continue;
            }
            let material = if arm.state == "glass" {
                &probe.glass
            } else {
                &piece.material
            };
            for place in &piece.places {
                commands.spawn((
                    ChildOf(holder),
                    Mesh3d(piece.mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    *place,
                ));
            }
        }
    }

    // Leave out what the arm leaves out of the room.
    let hide = |commands: &mut Commands, entity: Entity| {
        commands
            .entity(entity)
            .insert((Was(seen(entity, Visibility::Inherited)), Visibility::Hidden));
    };
    for (entity, worn, yard, rain, lit) in &room.0 {
        let walls = lit && worn.is_some();
        if yard && without("yard") || rain && without("rain") || walls && without("walls") {
            hide(&mut commands, entity);
        }
        if walls
            && without("textures")
            && let Some(worn) = worn
        {
            let worn = undone.1.get(entity).map_or(&worn.0, |(_, wore)| &wore.0);
            commands
                .entity(entity)
                .insert((Wore(worn.clone()), MeshMaterial3d(probe.plain.clone())));
        }
    }
    if without("tank") {
        hide(&mut commands, stand);
    }
    if without("ui") {
        for root in &room.1 {
            hide(&mut commands, root);
        }
    }
    let mut left = usize::from(without("one lamp"));
    for (entity, mut lamp) in &mut lamps {
        lamp.shadow_maps_enabled = !without("lamp shadows");
        if without("lamps") || left > 0 {
            left = left.saturating_sub(1);
            lamp.shadow_maps_enabled = false;
            hide(&mut commands, entity);
        }
    }
    for (eye, bloom, _) in &undone.2 {
        if let Some(bloom) = bloom {
            probe.bloom = Some(bloom.clone());
        }
        if without("bloom") {
            commands.entity(eye).remove::<Bloom>();
        } else if bloom.is_none()
            && let Some(bloom) = &probe.bloom
        {
            commands.entity(eye).insert(bloom.clone());
        }
    }
    info!(
        "inside_probe: arm {} cycle {} at {now:.3} s, tank {}, eye {:?}",
        arm.name,
        probe.next / count,
        arm.tank,
        arm.eye
    );
    probe.next += 1;
    probe.since = Some(now);
    probe.pictured = false;
}

/// Hold the eye where the arm on show wants it.
fn aim(
    probe: Res<Probe>,
    stands: Query<&Transform, (With<OnStand>, Without<EyeCamera>)>,
    mut eyes: Query<&mut Transform, With<EyeCamera>>,
) {
    if probe.since.is_none() {
        return;
    }
    let arm = &probe.plan.arms[(probe.next - 1) % probe.plan.arms.len()];
    let pose = match arm.eye {
        None => (arm.walk)
            .map_or_else(Eye::opening, |place| {
                Eye::at(place).expect("inside_probe: a place on the walk")
            })
            .pose(),
        Some((from, to)) => {
            let Some(stand) = stands.iter().next() else {
                return; // The stand is between two tanks.
            };
            let place = |at: [f32; 3]| stand.transform_point(Vec3::from(at));
            Transform::from_translation(place(from)).looking_at(place(to), Vec3::Y)
        }
    };
    for mut eye in &mut eyes {
        eye.set_if_neq(pose);
    }
}
