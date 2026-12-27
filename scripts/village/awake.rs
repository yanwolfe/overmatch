//! What keeps the broken houses of the game's building model awake (game state only): `probe.py`
//! writes this into a checkout for one hosted run. Never merged.
//!
//! From [`FROM_S`] on, once a second a line `village {"part":"awake", ...}` for every awake piece and
//! tank: where it is, how it moved over that second, and what touches it. In the seconds of
//! [`TRACED_S`] also a line `"part":"trace"` a tick for the bodies that moved most.

use std::collections::BTreeMap;
use std::sync::Mutex;

use avian3d::dynamics::solver::{
    islands::BodyIslandNode,
    solver_body::{SolverBodies, SolverBodyIndex},
};
use avian3d::prelude::{
    AngularVelocity, ColliderAabb, ComputedAngularInertia, ComputedMass,
    LinearVelocity, PhysicsLengthUnit, PhysicsSchedule, PhysicsStepSystems, Position,
    RigidBodyColliders, Rotation, SleepThreshold, SleepTimer, Sleeping,
};
use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;
use serde_json::{Value, json};

use crate::construction::breakage::{Breakage, Piece};
use crate::contact_transfer::ContactTransfers;
use crate::debris::{DebrisPiece, freeze::Frozen};
use crate::scatter::MapInstance;
use crate::tank::{Tank, TankServos};
use crate::track::contact::run_face::RunFace;

/// Ticks a second (`sim_tick::SIM_STEP`).
const RATE: u32 = 32;
const FROM_S: u32 = 38;
/// Guns sweeping (`VILLAGE_STILL_AIM_S`), then still.
const TRACED_S: [u32; 4] = [62, 63, 100, 101];
/// Bodies traced a tick, the most restless first.
const TRACED: usize = 14;

/// Per tank this second, from the belts' pass: its ticks, those with every grip sliding, those on a
/// support that can move, and the most such supports.
static VERDICTS: Mutex<BTreeMap<Entity, [u32; 4]>> = Mutex::new(BTreeMap::new());

pub(crate) fn verdict(tank: Entity, slides: bool, moving: usize) {
    let mut verdicts = VERDICTS.lock().expect("no writer panics");
    let row = verdicts.entry(tank).or_default();
    row[0] += 1;
    row[1] += u32::from(slides);
    row[2] += u32::from(moving > 0);
    row[3] = row[3].max(moving as u32);
}

type Awake = (
    Entity,
    (
        &'static Position,
        &'static Rotation,
        &'static LinearVelocity,
        &'static AngularVelocity,
    ),
    (
        &'static ComputedMass,
        &'static ComputedAngularInertia,
        &'static SolverBodyIndex,
    ),
    (
        &'static SleepThreshold,
        &'static SleepTimer,
        &'static BodyIslandNode,
    ),
    Option<&'static Piece>,
    Option<(&'static crate::CombatantId, &'static TankServos)>,
);

type Moving = (Without<Sleeping>, Or<(With<DebrisPiece>, With<Tank>)>);

#[derive(bevy::ecs::system::SystemParam)]
struct Reading<'w, 's> {
    bodies: Query<'w, 's, Awake, Moving>,
    transfers: Res<'w, ContactTransfers>,
    solver: Res<'w, SolverBodies>,
    unit: Res<'w, PhysicsLengthUnit>,
    houses: Query<'w, 's, (&'static MapInstance, &'static Breakage)>,
    pieces: Query<'w, 's, (&'static Piece, Has<Frozen>)>,
    tanks: Query<'w, 's, &'static crate::CombatantId, With<Tank>>,
    belts: Query<'w, 's, (), With<RunFace>>,
    names: Query<'w, 's, &'static Name>,
    parents: Query<'w, 's, &'static ChildOf>,
    members: Query<'w, 's, &'static RigidBodyColliders>,
    bounds: Query<'w, 's, &'static ColliderAabb>,
}

/// One body since the last line.
#[derive(Clone, Copy, Default)]
struct Watch {
    ticks: u32,
    /// Ticks the rest test failed.
    restless: u32,
    /// Ticks its sleep timer lost what a passed rest test had added: something zeroed it.
    zeroed: u32,
    /// Ticks its velocity at the step's start was not the last step's end.
    pushed: u32,
    speed: f32,
    spin: f32,
    path: f32,
    from: Vec3,
    at: Vec3,
    /// The last step's end: its velocities, whether it rested, its timer then.
    left: Option<(Vec3, Vec3, bool, f32)>,
}

#[derive(Resource, Default)]
struct Watched {
    tick: u32,
    bodies: EntityHashMap<Watch>,
    traced: Vec<Entity>,
}

/// What one body has against another, by its other side.
#[derive(Default)]
struct Meets {
    points: u32,
    normal_ns: f32,
    friction_ns: f32,
    /// The hardest closing, m/s, and the least gap, m.
    closing: f32,
    gap: f32,
    normal: Vec3,
    at: Vec3,
    mu: f32,
}

fn r(value: f32, scale: f32) -> f64 {
    (f64::from(value) * f64::from(scale)).round() / f64::from(scale)
}

fn v(value: Vec3, scale: f32) -> [f64; 3] {
    value.to_array().map(|x| r(x, scale))
}

impl Reading<'_, '_> {
    fn name(&self, body: Entity, collider: Entity) -> String {
        if let Ok((piece, frozen)) = self.pieces.get(body) {
            let word = if frozen { "frozen" } else { "piece" };
            return format!("{word}:{}:{}", piece.construction, body.to_bits());
        }
        if let Ok((id, _)) = self.houses.get(body) {
            return format!("house:{}", id.id);
        }
        if let Ok(combatant) = self.tanks.get(body) {
            let part = if self.belts.contains(collider) {
                "belt"
            } else {
                "hull"
            };
            let mut path = Vec::new();
            let mut at = collider;
            while path.len() < 3 {
                if let Ok(name) = self.names.get(at) {
                    path.push(name.as_str());
                }
                match self.parents.get(at) {
                    Ok(parent) => at = parent.parent(),
                    Err(_) => break,
                }
            }
            return format!("tank:{}:{part}:{}", combatant.0, path.join("<"));
        }
        "ground".to_owned()
    }

    /// What touches `body`, the most loaded first.
    fn meets(&self, body: Entity) -> Vec<Value> {
        let mut all: BTreeMap<String, Meets> = BTreeMap::new();
        for point in self.transfers.solver_groups().flatten() {
            let (other, collider, sign) = if point.reference == body {
                (point.other, point.other_collider, -1.0)
            } else if point.other == body {
                (point.reference, point.reference_collider, 1.0)
            } else {
                continue;
            };
            let meets = all.entry(self.name(other, collider)).or_insert(Meets {
                gap: f32::INFINITY,
                closing: f32::NEG_INFINITY,
                ..default()
            });
            let normal = point.impulse.dot(point.normal);
            meets.points += 1;
            meets.normal_ns += normal;
            meets.friction_ns += (point.impulse - normal * point.normal).length();
            meets.closing = meets.closing.max(point.closing_speed);
            meets.gap = meets.gap.min(point.gap);
            // Toward `body`.
            meets.normal = sign * point.normal;
            meets.at = point.point;
            meets.mu = point.friction;
        }
        let mut rows: Vec<_> = all.into_iter().collect();
        rows.sort_by(|a, b| b.1.normal_ns.total_cmp(&a.1.normal_ns));
        rows.into_iter()
            .map(|(with, m)| {
                json!({
                    "with": with, "n": m.points, "ns": r(m.normal_ns, 10.0),
                    "fr": r(m.friction_ns, 10.0), "cl": r(m.closing, 1e3), "gap": r(m.gap, 1e4),
                    "up": v(m.normal, 1e2), "at": v(m.at, 1e3), "mu": r(m.mu, 1e2),
                })
            })
            .collect()
    }

    fn what(&self, piece: &Piece) -> Value {
        let Some((id, body)) = self
            .houses
            .iter()
            .find(|(id, _)| id.ordinal == piece.construction)
        else {
            return Value::Null;
        };
        let (layout, asset) = (&body.kind.layout, &body.kind.asset);
        let mut elements: BTreeMap<&str, (&str, u32)> = BTreeMap::new();
        for &chunk in &piece.chunks {
            let element = &asset.elements[usize::from(layout.element_of[usize::from(chunk)])];
            elements
                .entry(element.name.as_str())
                .or_insert((asset.materials[usize::from(element.material)].as_str(), 0))
                .1 += 1;
        }
        json!({"house": id.id, "chunks": piece.chunks.len(), "elements": elements})
    }
}

/// A body's velocity set between two steps shows here, before the solver moves it.
fn before(
    mut watched: ResMut<Watched>,
    bodies: Query<(Entity, &LinearVelocity, &AngularVelocity)>,
) {
    for (&body, watch) in watched.bodies.iter_mut() {
        if let (Some((linear, angular, ..)), Ok((_, now, spin))) = (watch.left, bodies.get(body)) {
            watch.pushed += u32::from(now.0 != linear || spin.0 != angular);
        }
    }
}

fn after(
    mut watched: ResMut<Watched>,
    world: Reading,
    load: Option<Res<super::loadtest::Loadtest>>,
) {
    if !load.is_some_and(|load| load.recording()) {
        return;
    }
    let watched = &mut *watched;
    watched.tick += 1;
    let (tick, second) = (watched.tick, watched.tick / RATE);
    if second < FROM_S {
        return;
    }
    let dt = crate::sim_tick::SIM_STEP.dt();
    let mut seen: Vec<Entity> = Vec::new();
    for (body, (at, turn, linear, angular), (mass, inertia, index), (rest, timer, _), ..) in
        &world.bodies
    {
        let Some(state) = world.solver.get(*index) else {
            continue;
        };
        seen.push(body);
        let rests =
            crate::avian_ext::rest_test::at_rest(state, rest, world.unit.0, *mass, *inertia, *turn);
        let watch = watched.bodies.entry(body).or_insert(Watch {
            from: at.0,
            at: at.0,
            ..default()
        });
        if let Some((_, _, rested, was)) = watch.left {
            watch.zeroed += u32::from(rested && timer.0 < was + 0.5 * dt);
        }
        watch.ticks += 1;
        watch.restless += u32::from(!rests);
        watch.speed = watch.speed.max(linear.0.length());
        watch.spin = watch.spin.max(angular.0.length());
        watch.path += watch.at.distance(at.0);
        watch.at = at.0;
        watch.left = Some((linear.0, angular.0, rests, timer.0));
    }
    seen.sort_unstable();
    watched
        .bodies
        .retain(|body, _| seen.binary_search(body).is_ok());

    if TRACED_S.contains(&second) {
        for &body in &watched.traced {
            let Ok((_, (at, turn, linear, angular), _, (_, timer, island), ..)) =
                world.bodies.get(body)
            else {
                continue;
            };
            let row = json!({
                "part": "trace", "tick": tick, "body": body.to_bits(), "at": v(at.0, 1e5),
                "turn": turn.0.to_array().map(|x| r(x, 1e6)), "v": v(linear.0, 1e4),
                "w": v(angular.0, 1e4), "timer": r(timer.0, 1e3),
                "island": island.island_id().0, "meets": world.meets(body),
            });
            println!("village {row}");
        }
    }

    if tick % RATE != 0 {
        return;
    }
    let verdicts = std::mem::take(&mut *VERDICTS.lock().expect("no writer panics"));
    let mut worst: Vec<(u32, Entity)> = Vec::new();
    for (body, (at, turn, linear, angular), (mass, ..), (_, timer, island), piece, tank) in
        &world.bodies
    {
        let Some(watch) = watched.bodies.get_mut(&body) else {
            continue;
        };
        worst.push((watch.restless, body));
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for collider in world.members.get(body).into_iter().flatten() {
            if let Ok(bounds) = world.bounds.get(collider) {
                low = low.min(bounds.min);
                high = high.max(bounds.max);
            }
        }
        let mut row = json!({
            "part": "awake", "s": second, "body": body.to_bits(), "island": island.island_id().0,
            "kg": r(mass.value(), 10.0), "at": v(at.0, 1e3),
            "turn": turn.0.to_array().map(|x| r(x, 1e4)), "low": v(low, 1e2), "high": v(high, 1e2),
            "v": r(linear.0.length(), 1e4), "w": r(angular.0.length(), 1e4),
            "v_max": r(watch.speed, 1e4), "w_max": r(watch.spin, 1e4),
            "ticks": watch.ticks, "restless": watch.restless, "zeroed": watch.zeroed,
            "pushed": watch.pushed, "timer": r(timer.0, 1e3),
            "moved": r(watch.from.distance(at.0), 1e5), "path": r(watch.path, 1e5),
            "meets": world.meets(body),
        });
        if let Some(piece) = piece {
            row["what"] = world.what(piece);
        }
        if let Some((combatant, servos)) = tank {
            row["tank"] = json!(combatant.0);
            row["servos"] = json!(format!("{:?}", servos.states));
            row["belts"] = json!(verdicts.get(&body));
        }
        println!("village {row}");
        *watch = Watch {
            from: at.0,
            at: at.0,
            left: watch.left,
            ..default()
        };
    }
    worst.sort_unstable_by(|a, b| b.cmp(a));
    watched.traced = worst
        .into_iter()
        .take(TRACED)
        .map(|(_, body)| body)
        .collect();
}

pub(super) fn install(app: &mut App) {
    app.init_resource::<Watched>().add_systems(
        PhysicsSchedule,
        (
            before.in_set(PhysicsStepSystems::First),
            after
                .after(PhysicsStepSystems::Solver)
                .after(crate::track::contact::BeltClose)
                .before(PhysicsStepSystems::Sleeping),
        ),
    );
}
