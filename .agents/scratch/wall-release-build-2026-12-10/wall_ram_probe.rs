//! INSTRUMENT, deleted in a later commit: the wall-ram probe (`WALL_RAM_PROBE=<path>`), in the
//! game's environment destruction model, game state only. On the authority, from the step the
//! scripted tank first moves to [`AFTER_S`] after it first touches a construction, every physics
//! step writes one JSON line: the tank, every awake loose piece, and the cells freed. A piece whose
//! fastest chunk first outruns the tank, or rises faster than 1 m/s, gets trace lines for its last
//! three steps: every solver contact on it (overlap, warm start, law, impulse, pair age) and every
//! change to its velocity the solver did not make. Every piece row sums its step's contacts by the
//! other body's kind, with the energy they gave the pair: the impulse on the piece times the mean
//! over the step of the two bodies' relative velocity at the point, which a contact that only
//! stops or pushes keeps at or under zero. Every piece row ends with its pusher's speeds: over
//! the moving bodies (hull, run, piece) holding a point on it with a positive normal impulse in
//! the step, the greatest speed of such a body at its point at the step's start, and at its end,
//! m/s; null when none does. The done line carries the largest overdraw `reaction_bound::account` counted, J:
//! what one substep's count passed the work its budget had left.
//!
//! The census (`WALL_RAM_CENSUS=<path>`): once the map's constructions stand, one JSON line per
//! law chunk of a placed construction that reaches under the ground (`HeightGrid::height_at` at
//! any hull corner), with how its site holds it ([`census`]), and one line per construction
//! with its counts and the greatest change of slope under it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Write as _;
use std::io::Write as _;

use avian3d::dynamics::integrator::{IntegrationSystems, VelocityIntegrationData};
use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::avian_ext::compliance::Laws;
use crate::construction::breakage::bounded::BoundAccount;
use crate::construction::breakage::{Breakage, ChunkCollider, Piece};
use crate::contact_transfer::ContactTransfers;
use crate::tank::Tank;
use crate::track::contact::soft_run::SoftRun;
use crate::track::sim::TrackContacts;

/// Recorded after the first touch, s.
const AFTER_S: f64 = 5.0;
/// Recorded at most without a touch, s: a slow drive's approach.
const GIVE_UP_S: f64 = 60.0;
/// Pieces traced at most per run.
const TRACES: usize = 24;

/// The largest overdraw `reaction_bound::account` counted, J, and how many substep counts
/// passed their budget's work left.
static OVERDRAW: std::sync::Mutex<(f32, usize)> = std::sync::Mutex::new((0.0, 0));

/// `account`'s instrument line: a budget's count for a substep against the work it had left.
pub(crate) fn overdraw(count: f32, left: f32) {
    let passed = count - left.max(0.0);
    if passed > 0.0 {
        let mut record = OVERDRAW
            .lock()
            .expect("the overdraw record is never poisoned");
        record.0 = record.0.max(passed);
        record.1 += 1;
    }
}

/// `seconds` in physics steps at the build's rate.
fn steps_in(seconds: f64) -> u64 {
    (seconds / crate::sim_tick::SIM_STEP.dt_f64()).round() as u64
}

#[derive(Clone, Copy)]
struct PointSnap {
    sep: f32,
    pen: f32,
    base_pen: f32,
    warm: f32,
    warm_tangent: f32,
    compliant: bool,
    spring: [f32; 3],
    max: f32,
    meff: f32,
}

struct Snap {
    pair: (Entity, Entity),
    law: Option<[f32; 3]>,
    flags: u32,
    restitution: f32,
    tangent_velocity: Vec3,
    points: Vec<PointSnap>,
}

#[derive(Clone)]
struct ContactRec {
    other_kind: &'static str,
    other: Entity,
    collider: Entity,
    other_collider: Entity,
    point: Vec3,
    normal: Vec3,
    snap: PointSnap,
    law: Option<[f32; 3]>,
    flags: u32,
    restitution: f32,
    tangent_velocity: Vec3,
    impulse: Vec3,
    closing: f32,
    friction: f32,
    pair_first: u64,
    work: f32,
    /// The energy the impulse gave the pair over the step, J.
    pair_work: f32,
}

/// A body's centre of mass at the step's end, world, and its velocity at the step's start and end.
#[derive(Clone, Copy)]
struct Motion {
    com: Vec3,
    v0: Vec3,
    w0: Vec3,
    v1: Vec3,
    w1: Vec3,
}

impl Motion {
    /// The mean over the step of the velocity at `point`.
    fn mean_at(&self, point: Vec3) -> Vec3 {
        let r = point - self.com;
        0.5 * ((self.v0 + self.w0.cross(r)) + (self.v1 + self.w1.cross(r)))
    }
}

/// A piece's contacts of one kind in one step: count, deepest overlap (m), impulse on the piece
/// (N·s), work on the piece (J), energy given the pair (J).
#[derive(Clone, Copy, Default)]
struct KindSum {
    count: usize,
    pen: f32,
    impulse: Vec3,
    work: f32,
    pair_work: f32,
}

#[derive(Clone, Default)]
struct PieceStep {
    v0: Vec3,
    w0: Vec3,
    v1: Vec3,
    w1: Vec3,
    between: Vec3,
    aext: Vec3,
    dv_contacts: Vec3,
    residual: Vec3,
    ke0: f32,
    ke1: f32,
    contacts: Vec<ContactRec>,
}

struct Known {
    first_step: u64,
}

#[derive(PartialEq)]
enum Phase {
    Waiting,
    Recording,
    Done,
}

#[derive(Resource)]
struct Probe {
    out: std::io::BufWriter<std::fs::File>,
    phase: Phase,
    step: u64,
    tick: u32,
    first_touch: Option<u64>,
    known: HashMap<Entity, Known>,
    chunk_owner: HashMap<(u16, u16), Entity>,
    start: HashMap<Entity, (Vec3, Vec3)>,
    end: HashMap<Entity, Vec3>,
    pre: Vec<Snap>,
    accel: HashMap<Entity, Vec3>,
    pair_first: HashMap<(Entity, Entity), u64>,
    ring: VecDeque<(u64, HashMap<Entity, PieceStep>)>,
    crossed: HashSet<Entity>,
    traced: usize,
}

impl Probe {
    fn line(&mut self, text: &str) {
        self.out
            .write_all(text.as_bytes())
            .and_then(|()| self.out.write_all(b"\n"))
            .expect("the probe's file takes its lines");
    }
}

/// Mount the census when `WALL_RAM_CENSUS` names its output file, and the probe when
/// `WALL_RAM_PROBE` does; inert otherwise.
pub(crate) fn install(app: &mut App) {
    if let Some(path) = std::env::var_os("WALL_RAM_CENSUS") {
        app.insert_resource(Census { path, done: false })
            .add_systems(Update, census);
    }
    let Some(path) = std::env::var_os("WALL_RAM_PROBE") else {
        return; // The probe is off.
    };
    let file =
        std::fs::File::create(&path).unwrap_or_else(|err| panic!("WALL_RAM_PROBE {path:?}: {err}"));
    app.insert_resource(Probe {
        out: std::io::BufWriter::new(file),
        phase: Phase::Waiting,
        step: 0,
        tick: 0,
        first_touch: None,
        known: HashMap::new(),
        chunk_owner: HashMap::new(),
        start: HashMap::new(),
        end: HashMap::new(),
        pre: Vec::new(),
        accel: HashMap::new(),
        pair_first: HashMap::new(),
        ring: VecDeque::new(),
        crossed: HashSet::new(),
        traced: 0,
    })
    .add_systems(
        PhysicsSchedule,
        (
            on_first.in_set(PhysicsStepSystems::First),
            on_pre
                .in_set(SolverSystems::PreSubstep)
                .after(crate::contact_transfer::PrepareReading)
                .after(IntegrationSystems::UpdateVelocityIncrements),
            on_last.in_set(PhysicsStepSystems::Last),
        ),
    );
}

fn trim_comma(text: &mut String) {
    if text.ends_with(',') {
        text.pop();
    }
}

fn v3(text: &mut String, v: Vec3) {
    let _ = write!(text, "[{:.4},{:.4},{:.4}]", v.x, v.y, v.z);
}

fn kinetic(mass: f32, inertia: &ComputedAngularInertia, rotation: Quat, v: Vec3, w: Vec3) -> f32 {
    let (principal, frame) = inertia.principal_angular_inertia_with_local_frame();
    let local = (rotation * frame).inverse() * w;
    0.5 * mass * v.length_squared() + 0.5 * (principal * local * local).element_sum()
}

#[derive(SystemParam)]
struct FirstParams<'w, 's> {
    probe: ResMut<'w, Probe>,
    clock: Option<Res<'w, crate::ShotClock>>,
    account: Res<'w, BoundAccount>,
    tanks: Query<'w, 's, (Entity, &'static LinearVelocity, &'static AngularVelocity), With<Tank>>,
    pieces: Query<
        'w,
        's,
        (
            Entity,
            &'static Piece,
            &'static LinearVelocity,
            &'static AngularVelocity,
        ),
    >,
}

fn on_first(mut p: FirstParams) {
    let probe = &mut *p.probe;
    match probe.phase {
        Phase::Done => return,
        Phase::Waiting => {
            let moving = p.tanks.iter().any(|(_, v, _)| v.0.length() > 0.3);
            if !moving {
                return; // The drive has not begun.
            }
            probe.phase = Phase::Recording;
            let bake = std::env::var("OVERMATCH_CONSTRUCTION_BAKE").unwrap_or_default();
            let step = crate::sim_tick::SIM_STEP;
            probe.line(&format!(
                "{{\"start\":true,\"bake\":\"{bake}\",\"dt\":{:.7},\"substeps\":{}}}",
                step.dt_f64(),
                step.substeps
            ));
        }
        Phase::Recording => {}
    }
    probe.step += 1;
    probe.tick = p.clock.as_deref().map_or(0, |clock| clock.0.raw());
    probe.start.clear();
    for (e, v, w) in &p.tanks {
        probe.start.insert(e, (v.0, w.0));
    }
    let mut births = Vec::new();
    for (e, piece, v, w) in &p.pieces {
        probe.start.insert(e, (v.0, w.0));
        if probe.known.contains_key(&e) {
            continue;
        }
        let parent = (piece.chunks.iter())
            .find_map(|&c| probe.chunk_owner.get(&(piece.construction, c)).copied());
        let freed = (piece.chunks.iter())
            .filter(|&&c| p.account.freed.contains(&(piece.construction, c)))
            .count();
        let mut text = format!(
            "{{\"birth\":{},\"step\":{},\"tick\":{},\"born\":{},\"construction\":{},\"freed\":{},\"parent\":{},\"v\":",
            e.index_u32(),
            probe.step,
            probe.tick,
            piece.born,
            piece.construction,
            freed,
            parent.map_or(-1, |parent| i64::from(parent.index_u32())),
        );
        v3(&mut text, v.0);
        text.push_str(",\"w\":");
        v3(&mut text, w.0);
        let _ = write!(text, ",\"chunks\":{:?}}}", piece.chunks);
        births.push(text);
        for &c in &piece.chunks {
            probe.chunk_owner.insert((piece.construction, c), e);
        }
        probe.known.insert(
            e,
            Known {
                first_step: probe.step,
            },
        );
    }
    for text in births {
        probe.line(&text);
    }
    if !p.account.freed.is_empty() {
        let freed: Vec<String> = (p.account.freed.iter())
            .map(|(construction, chunk)| format!("[{construction},{chunk}]"))
            .collect();
        let text = format!(
            "{{\"freed\":[{}],\"step\":{},\"tick\":{}}}",
            freed.join(","),
            probe.step,
            probe.tick
        );
        probe.line(&text);
    }
}

#[derive(SystemParam)]
struct PreParams<'w, 's> {
    probe: ResMut<'w, Probe>,
    graph: Res<'w, ConstraintGraph>,
    contacts: Res<'w, ContactGraph>,
    laws: Res<'w, Laws>,
    substep: Res<'w, Time<Substeps>>,
    gravity: Res<'w, Gravity>,
    bodies: Query<
        'w,
        's,
        (
            Entity,
            &'static VelocityIntegrationData,
            Option<&'static GravityScale>,
        ),
        Or<(With<Piece>, With<Tank>)>,
    >,
}

fn on_pre(mut p: PreParams) {
    if p.probe.phase != Phase::Recording {
        return;
    }
    let probe = &mut *p.probe;
    probe.pre.clear();
    for color in &p.graph.colors {
        for constraint in &color.contact_constraints {
            let (_, pair) = p
                .contacts
                .get_by_id(constraint.contact_id)
                .expect("a prepared constraint's pair is in the contact graph");
            let manifold = &pair.manifolds[constraint.manifold_index];
            let law = p
                .laws
                .get(constraint.contact_id, constraint.manifold_index)
                .map(|law| [law.stiffness, law.damping, law.rest]);
            let points = (constraint.points.iter().zip(&manifold.points))
                .map(|(point, contact)| PointSnap {
                    sep: point.initial_separation,
                    pen: contact.penetration,
                    base_pen: contact.base_penetration,
                    warm: point.normal_part.impulse,
                    warm_tangent: point
                        .tangent_part
                        .as_ref()
                        .map_or(0.0, |part| part.impulse.length()),
                    compliant: point.normal_part.compliant,
                    spring: [
                        point.normal_part.spring.bias,
                        point.normal_part.spring.mass_scale,
                        point.normal_part.spring.impulse_scale,
                    ],
                    max: point.normal_part.max_impulse,
                    meff: point.normal_part.effective_mass,
                })
                .collect();
            probe.pre.push(Snap {
                pair: (pair.collider1, pair.collider2),
                law,
                flags: u32::from(pair.flags.bits()),
                restitution: constraint.restitution,
                tangent_velocity: constraint.tangent_velocity,
                points,
            });
        }
    }
    let h = p.substep.delta_secs();
    probe.accel.clear();
    for (e, data, scale) in &p.bodies {
        let g = p.gravity.0 * scale.map_or(1.0, |scale| scale.0);
        probe.accel.insert(e, data.linear_increment / h - g);
    }
}

type PieceRow = (
    Entity,
    &'static Piece,
    &'static Position,
    &'static Rotation,
    &'static LinearVelocity,
    &'static AngularVelocity,
    &'static ComputedMass,
    &'static ComputedAngularInertia,
    &'static ComputedCenterOfMass,
    Option<&'static Children>,
);

type TankRow = (
    Entity,
    &'static Position,
    &'static Rotation,
    &'static LinearVelocity,
    &'static AngularVelocity,
    &'static ComputedMass,
    &'static ComputedAngularInertia,
    Option<&'static TrackContacts>,
    &'static ComputedCenterOfMass,
);

#[derive(SystemParam)]
struct LastParams<'w, 's> {
    probe: ResMut<'w, Probe>,
    transfers: Res<'w, ContactTransfers>,
    gravity: Res<'w, Gravity>,
    time: Res<'w, Time>,
    tanks: Query<'w, 's, TankRow, With<Tank>>,
    pieces: Query<'w, 's, PieceRow>,
    world: LastWorld<'w, 's>,
}

#[derive(SystemParam)]
struct LastWorld<'w, 's> {
    chunk_poses: Query<'w, 's, (&'static ChunkCollider, &'static Transform)>,
    roots: Query<'w, 's, (), (With<Breakage>, Without<Piece>)>,
    runs: Query<'w, 's, (), With<SoftRun>>,
    collider_of: Query<'w, 's, &'static ColliderOf>,
    rigid: Query<'w, 's, &'static RigidBody>,
    piece_set: Query<'w, 's, (), With<Piece>>,
}

impl LastWorld<'_, '_> {
    fn kind(&self, body: Entity, collider: Entity, tank: Option<Entity>) -> &'static str {
        if Some(body) == tank {
            if self.runs.contains(collider) {
                "run"
            } else {
                "hull"
            }
        } else if self.piece_set.contains(body) {
            "piece"
        } else if self.roots.contains(body) {
            "standing"
        } else if self.rigid.get(body).is_ok_and(RigidBody::is_static) {
            "static"
        } else {
            "dyn"
        }
    }
}

struct TankState {
    entity: Entity,
    speed: f32,
    text: String,
}

fn tank_state(p: &LastParams) -> (Option<TankState>, usize, f32) {
    let mut belts = 0;
    let mut belt_load = 0.0;
    let Some((e, pos, rot, v, w, mass, inertia, contacts, _)) = p.tanks.iter().next() else {
        return (None, 0, 0.0); // No tank stands yet.
    };
    for contact in contacts
        .into_iter()
        .flat_map(|sides| sides.0.iter().flatten())
    {
        let Some(collider) = contact.collider else {
            continue; // The terrain field.
        };
        let Ok(of) = p.world.collider_of.get(collider) else {
            continue; // A collider gone since the read.
        };
        if p.world.roots.contains(of.body) || p.world.piece_set.contains(of.body) {
            belts += 1;
            belt_load += contact.load;
        }
    }
    let ke = kinetic(mass.value(), inertia, rot.0, v.0, w.0);
    let mut text = String::new();
    v3(&mut text, pos.0);
    text.push(',');
    v3(&mut text, v.0);
    text.push(',');
    v3(&mut text, w.0);
    let _ = write!(text, ",{ke:.1}");
    let state = TankState {
        entity: e,
        speed: v.0.length(),
        text,
    };
    (Some(state), belts, belt_load)
}

/// Every solver point on a loose piece this step, oriented into the piece, by piece; the tank's
/// touches on construction bodies; and the tank's deepest overlap on a standing cell and on a
/// piece, m.
fn contacts_by_piece(
    p: &mut LastParams,
    tank: Option<Entity>,
) -> (HashMap<Entity, Vec<ContactRec>>, usize, [f32; 2]) {
    let mut by_piece: HashMap<Entity, Vec<ContactRec>> = HashMap::new();
    let mut touches = 0;
    let mut hull_pen = [0.0_f32; 2];
    let step = p.probe.step;
    let groups: Vec<&[crate::contact_transfer::ContactTransfer]> =
        p.transfers.solver_groups().collect();
    assert_eq!(
        groups.len(),
        p.probe.pre.len(),
        "the probe snapshots every solver constraint once, in the reading's order"
    );
    let pre = std::mem::take(&mut p.probe.pre);
    for (group, snap) in groups.into_iter().zip(&pre) {
        assert_eq!(
            group.len(),
            snap.points.len(),
            "a constraint's points, one for one"
        );
        let key = (snap.pair.0.min(snap.pair.1), snap.pair.0.max(snap.pair.1));
        let first = *p.probe.pair_first.entry(key).or_insert(step);
        for (transfer, point) in group.iter().zip(&snap.points) {
            let sides = [
                (
                    transfer.reference,
                    transfer.reference_collider,
                    transfer.other,
                    transfer.other_collider,
                    -1.0,
                ),
                (
                    transfer.other,
                    transfer.other_collider,
                    transfer.reference,
                    transfer.reference_collider,
                    1.0,
                ),
            ];
            for (body, collider, other, other_collider, sign) in sides {
                let standing = p.world.roots.contains(body);
                if Some(other) == tank
                    && (standing || p.world.piece_set.contains(body))
                    && (point.sep <= 0.0 || transfer.impulse != Vec3::ZERO)
                {
                    touches += 1;
                    let deepest = &mut hull_pen[usize::from(!standing)];
                    *deepest = deepest.max(point.pen);
                }
                if !p.world.piece_set.contains(body) {
                    continue;
                }
                by_piece.entry(body).or_default().push(ContactRec {
                    other_kind: p.world.kind(other, other_collider, tank),
                    other,
                    collider,
                    other_collider,
                    point: transfer.point,
                    normal: transfer.normal * sign,
                    snap: *point,
                    law: snap.law,
                    flags: snap.flags,
                    restitution: snap.restitution,
                    tangent_velocity: snap.tangent_velocity,
                    impulse: transfer.impulse * sign,
                    closing: transfer.closing_speed,
                    friction: transfer.friction,
                    pair_first: first,
                    work: 0.0,
                    pair_work: 0.0,
                });
            }
        }
    }
    (by_piece, touches, hull_pen)
}

fn on_last(mut p: LastParams) {
    if p.probe.phase != Phase::Recording {
        return;
    }
    let dt = p.time.delta_secs();
    let (tank, belts, belt_load) = tank_state(&p);
    let tank_entity = tank.as_ref().map(|tank| tank.entity);
    let tank_speed = tank.as_ref().map_or(0.0, |tank| tank.speed);
    let (mut by_piece, touches, hull_pen) = contacts_by_piece(&mut p, tank_entity);
    // Static bodies and standing cells are absent: they move at nothing.
    let mut motions: HashMap<Entity, Motion> = HashMap::new();
    for (e, _, pos, rot, v, w, _, _, com, _) in &p.pieces {
        let (v0, w0) = p.probe.start.get(&e).copied().unwrap_or((v.0, w.0));
        let com = pos.0 + rot.0 * com.0;
        let (v1, w1) = (v.0, w.0);
        motions.insert(
            e,
            Motion {
                com,
                v0,
                w0,
                v1,
                w1,
            },
        );
    }
    for (e, pos, rot, v, w, _, _, _, com) in &p.tanks {
        let (v0, w0) = p.probe.start.get(&e).copied().unwrap_or((v.0, w.0));
        let com = pos.0 + rot.0 * com.0;
        let (v1, w1) = (v.0, w.0);
        motions.insert(
            e,
            Motion {
                com,
                v0,
                w0,
                v1,
                w1,
            },
        );
    }
    let step = p.probe.step;
    if p.probe.first_touch.is_none() && (touches > 0 || belts > 0) {
        p.probe.first_touch = Some(step);
    }
    let touched = p.probe.first_touch.is_some();
    let g = p.gravity.0;
    let mut rows = String::new();
    let (mut ke_sum, mut pe_sum, mut count) = (0.0_f32, 0.0_f32, 0_usize);
    let mut steps: HashMap<Entity, PieceStep> = HashMap::new();
    let mut crossing = Vec::new();
    for (e, _, pos, rot, v, w, mass, inertia, com, children) in &p.pieces {
        count += 1;
        let m = mass.value();
        let com_w = pos.0 + rot.0 * com.0;
        let ke1 = kinetic(m, inertia, rot.0, v.0, w.0);
        ke_sum += ke1;
        pe_sum += m * -g.y * com_w.y;
        let (v0, w0) = p.probe.start.get(&e).copied().unwrap_or((v.0, w.0));
        let between = p.probe.end.get(&e).map_or(Vec3::ZERO, |&end| v0 - end);
        p.probe.end.insert(e, v.0);
        let mut chunk_max = (0.0_f32, 0.0_f32);
        for &child in children.into_iter().flatten() {
            let Ok((_, local)) = p.world.chunk_poses.get(child) else {
                continue; // A child without a chunk address.
            };
            let at = pos.0 + rot.0 * local.translation;
            let velocity = v.0 + w.0.cross(at - com_w);
            chunk_max.0 = chunk_max.0.max(velocity.length());
            chunk_max.1 = chunk_max.1.max(velocity.y);
        }
        let aext = p.probe.accel.get(&e).copied().unwrap_or(Vec3::ZERO);
        let mut contacts = by_piece.remove(&e).unwrap_or_default();
        let mut dv = Vec3::ZERO;
        let own = motions[&e];
        let mut kinds: Vec<(&'static str, KindSum)> = Vec::new();
        for contact in &mut contacts {
            dv += contact.impulse / m;
            let mean = own.mean_at(contact.point);
            let other =
                (motions.get(&contact.other)).map_or(Vec3::ZERO, |o| o.mean_at(contact.point));
            contact.work = contact.impulse.dot(mean);
            contact.pair_work = contact.impulse.dot(mean - other);
            let at = match kinds
                .iter()
                .position(|(kind, _)| *kind == contact.other_kind)
            {
                Some(at) => at,
                None => {
                    kinds.push((contact.other_kind, KindSum::default()));
                    kinds.len() - 1
                }
            };
            let sum = &mut kinds[at].1;
            sum.count += 1;
            sum.pen = sum.pen.max(contact.snap.pen);
            sum.impulse += contact.impulse;
            sum.work += contact.work;
            sum.pair_work += contact.pair_work;
        }
        // The pusher: the fastest moving body pressing the piece, at its point, at the step's start.
        let push = (contacts.iter())
            .filter(|c| {
                matches!(c.other_kind, "hull" | "run" | "piece") && c.impulse.dot(c.normal) > 0.0
            })
            .filter_map(|c| {
                (motions.get(&c.other)).map(|o| {
                    let r = c.point - o.com;
                    (
                        (o.v0 + o.w0.cross(r)).length(),
                        (o.v1 + o.w1.cross(r)).length(),
                    )
                })
            })
            .reduce(|(a, b), (c, d)| (a.max(c), b.max(d)));
        let awake = v.0.length() > 1e-4 || w.0.length() > 1e-4 || !contacts.is_empty();
        let residual = v.0 - v0 - (g + aext) * dt - dv;
        let ke0 = kinetic(m, inertia, rot.0, v0, w0);
        if awake {
            let _ = write!(rows, "[{},{:.2},", e.index_u32(), m);
            v3(&mut rows, com_w);
            rows.push(',');
            v3(&mut rows, v.0);
            rows.push(',');
            v3(&mut rows, w.0);
            let _ = write!(
                rows,
                ",{:.3},{:.3},{:.3},{:.3},{{",
                ke1,
                chunk_max.0,
                chunk_max.1,
                aext.length()
            );
            for (kind, sum) in &kinds {
                let _ = write!(rows, "\"{kind}\":[{},{:.4},", sum.count, sum.pen);
                v3(&mut rows, sum.impulse);
                let _ = write!(rows, ",{:.2},{:.2}],", sum.work, sum.pair_work);
            }
            trim_comma(&mut rows);
            match push {
                Some((start, end)) => {
                    let _ = write!(rows, "}},{start:.3},{end:.3}],");
                }
                None => rows.push_str("},null,null],"),
            }
        }
        if touched
            && !p.probe.crossed.contains(&e)
            && (chunk_max.0 > tank_speed || chunk_max.1 > 1.0)
        {
            p.probe.crossed.insert(e);
            crossing.push((e, chunk_max));
        }
        steps.insert(
            e,
            PieceStep {
                v0,
                w0,
                v1: v.0,
                w1: w.0,
                between,
                aext,
                dv_contacts: dv,
                residual,
                ke0,
                ke1,
                contacts,
            },
        );
    }
    trim_comma(&mut rows);
    let tank_text = tank.map_or_else(|| "null".to_owned(), |tank| format!("[{}]", tank.text));
    let line = format!(
        "{{\"step\":{step},\"tick\":{},\"dt\":{dt:.5},\"tank\":{tank_text},\"touch\":[{touches},{belts},{belt_load:.0}],\"hull_pen\":[{:.4},{:.4}],\"n\":{count},\"ke\":{ke_sum:.2},\"pe\":{pe_sum:.1},\"p\":[{rows}]}}",
        p.probe.tick, hull_pen[0], hull_pen[1],
    );
    p.probe.line(&line);
    p.probe.ring.push_back((step, steps));
    while p.probe.ring.len() > 3 {
        p.probe.ring.pop_front();
    }
    trace(&mut p, &crossing, tank_speed);
    let done = match p.probe.first_touch {
        Some(first) => step >= first + steps_in(AFTER_S),
        None => step >= steps_in(GIVE_UP_S),
    };
    if done {
        let first = (p.probe.first_touch).map_or_else(|| "null".to_owned(), |s| s.to_string());
        let (most, times) = *OVERDRAW
            .lock()
            .expect("the overdraw record is never poisoned");
        let text = format!(
            "{{\"done\":true,\"first_touch\":{first},\"overdraw\":{most:.4},\"overdrawn\":{times}}}"
        );
        p.probe.line(&text);
        p.probe.out.flush().expect("the probe's file flushes");
        p.probe.phase = Phase::Done;
    }
}

fn trace(p: &mut LastParams, crossing: &[(Entity, (f32, f32))], tank_speed: f32) {
    let mut lines = Vec::new();
    for &(e, (fastest, rising)) in crossing {
        if p.probe.traced >= TRACES {
            break;
        }
        p.probe.traced += 1;
        let first_step = p.probe.known.get(&e).map_or(0, |known| known.first_step);
        for (step, steps) in &p.probe.ring {
            let Some(s) = steps.get(&e) else {
                continue; // Not yet a piece at that step.
            };
            let mut text = format!(
                "{{\"trace\":{},\"at\":{},\"step\":{step},\"first_step\":{first_step},\"fastest\":{fastest:.3},\"rising\":{rising:.3},\"tank_speed\":{tank_speed:.3},\"ke0\":{:.2},\"ke1\":{:.2}",
                e.index_u32(),
                p.probe.step,
                s.ke0,
                s.ke1
            );
            for (name, value) in [
                ("v0", s.v0),
                ("w0", s.w0),
                ("v1", s.v1),
                ("w1", s.w1),
                ("between", s.between),
                ("aext", s.aext),
                ("dv_contacts", s.dv_contacts),
                ("residual", s.residual),
            ] {
                let _ = write!(text, ",\"{name}\":");
                v3(&mut text, value);
            }
            text.push_str(",\"contacts\":[");
            for c in &s.contacts {
                let _ = write!(
                    text,
                    "{{\"kind\":\"{}\",\"other\":{},\"collider\":{},\"other_collider\":{},\"point\":",
                    c.other_kind,
                    c.other.index_u32(),
                    c.collider.index_u32(),
                    c.other_collider.index_u32()
                );
                v3(&mut text, c.point);
                text.push_str(",\"n\":");
                v3(&mut text, c.normal);
                text.push_str(",\"J\":");
                v3(&mut text, c.impulse);
                let _ = write!(
                    text,
                    ",\"Jn\":{:.4},\"work\":{:.3},\"pair_work\":{:.3},\"sep\":{:.4},\"pen\":{:.4},\"base_pen\":{:.4},\"warm\":{:.4},\"warm_t\":{:.4},\"compliant\":{},\"spring\":[{:.4},{:.4},{:.4}],\"law\":{},\"max\":{},\"meff\":{:.3},\"closing\":{:.4},\"friction\":{:.3},\"restitution\":{:.3},\"tv\":",
                    c.impulse.dot(c.normal),
                    c.work,
                    c.pair_work,
                    c.snap.sep,
                    c.snap.pen,
                    c.snap.base_pen,
                    c.snap.warm,
                    c.snap.warm_tangent,
                    c.snap.compliant,
                    c.snap.spring[0],
                    c.snap.spring[1],
                    c.snap.spring[2],
                    c.law.map_or_else(
                        || "null".to_owned(),
                        |law| format!("[{:.1},{:.1},{:.4}]", law[0], law[1], law[2])
                    ),
                    // Unbounded is JSON's null.
                    if c.snap.max.is_finite() {
                        format!("{:.4e}", c.snap.max)
                    } else {
                        "null".to_owned()
                    },
                    c.snap.meff,
                    c.closing,
                    c.friction,
                    c.restitution,
                );
                v3(&mut text, c.tangent_velocity);
                let _ = write!(
                    text,
                    ",\"pair_first\":{},\"flags\":{}}},",
                    c.pair_first, c.flags
                );
            }
            trim_comma(&mut text);
            text.push_str("]}");
            lines.push(text);
        }
    }
    for text in lines {
        p.probe.line(&text);
    }
}

#[derive(Resource)]
struct Census {
    path: std::ffi::OsString,
    done: bool,
}

type CensusRoot = (
    &'static crate::scatter::MapInstance,
    &'static Transform,
    &'static Breakage,
);

/// The greatest change of slope between two ground triangles that share an edge, over the grid's
/// cells meeting the box `lo`..`hi` (world x, z): the norm of their gradients' difference. The
/// triangles are `HeightGrid::height_at`'s: per cell (p00, p10, p01) and (p10, p11, p01).
fn slope_change(grid: &crate::terrain_grid::HeightGrid, lo: Vec2, hi: Vec2) -> f32 {
    let n = grid.size() as usize;
    let s = grid.world_size() / (n - 1) as f32;
    let half = grid.half_extent();
    let cell = |x: f32| (((x + half) / s).floor().max(0.0) as usize).min(n - 2);
    let gradients = |i: usize, j: usize| {
        let h = |a: usize, b: usize| grid.sample(a, b);
        let lower = Vec2::new(h(i + 1, j) - h(i, j), h(i, j + 1) - h(i, j)) / s;
        let upper = Vec2::new(h(i + 1, j + 1) - h(i, j + 1), h(i + 1, j + 1) - h(i + 1, j)) / s;
        (lower, upper)
    };
    let mut most = 0.0_f32;
    for i in cell(lo.x)..=cell(hi.x) {
        for j in cell(lo.y)..=cell(hi.y) {
            let (lower, upper) = gradients(i, j);
            most = most.max((lower - upper).length());
            if i + 2 < n {
                most = most.max((upper - gradients(i + 1, j).0).length());
            }
            if j + 2 < n {
                most = most.max((upper - gradients(i, j + 1).0).length());
            }
        }
    }
    most
}

/// The greatest distance between two of `points`, m.
fn diameter(points: &[Vec3]) -> f32 {
    let mut most = 0.0_f32;
    for (k, a) in points.iter().enumerate() {
        for b in &points[k + 1..] {
            most = most.max(a.distance(*b));
        }
    }
    most
}

/// Once the map's constructions stand on its ground: every law chunk with a hull corner under the
/// ground, how the site holds it (`fracture::Footing`) and by what, and each construction's counts
/// with the greatest change of slope between ground triangles under it. Per chunk: `class` (clear,
/// buried, footed), `hold` (anchor, seam, ground, joints), its whole hull's deepest and shallowest
/// corner under the ground and its diameter, m; a footed chunk's part's kg, its deepest corner
/// under the ground and highest over it, m; its seam foot's area and the area of its baked joints
/// born separated under the cut, m²; an anchored one's deepest anchor seat under the ground, m.
fn census(
    mut state: ResMut<Census>,
    grid: Option<Res<crate::terrain_grid::HeightGrid>>,
    roots: Query<CensusRoot, (With<crate::construction::Body>, Without<Piece>)>,
) {
    use crate::construction::fracture::{Footing, Side};
    if state.done {
        return;
    }
    let Some(grid) = grid else {
        return; // The map's ground is not loaded yet.
    };
    if roots.is_empty() {
        return; // No construction stands yet.
    }
    let mut rows: Vec<(u16, String)> = Vec::new();
    for (instance, pose, breakage) in &roots {
        let kind = &breakage.kind;
        let layout = &kind.layout;
        let structure = &breakage.live.structure;
        let depth_at = |p: Vec3| {
            let w = pose.transform_point(p);
            grid.height_at(w.x, w.z) - w.y
        };
        // Reaching under, clear, buried, footed on anchors, footed on a seam foot.
        let mut counts = [0_usize; 5];
        let (mut lo, mut hi) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
        let mut lines = String::new();
        for c in 0..layout.chunks.len() {
            let block = &layout.blocks[c];
            for &p in &block.points {
                let w = pose.transform_point(p);
                lo = lo.min(w.xz());
                hi = hi.max(w.xz());
            }
            let depths: Vec<f32> = block.points.iter().map(|&p| depth_at(p)).collect();
            let deepest = depths.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if deepest <= 0.0 {
                continue; // Every corner stands above the ground.
            }
            let shallowest = depths.iter().copied().fold(f32::INFINITY, f32::min);
            let anchors: Vec<_> = (structure.joints.baked().iter())
                .filter(|joint| joint.a == c && joint.b == Side::Ground)
                .collect();
            let footing = structure.footing(c);
            let (class, hold) = match footing {
                Footing::Clear if anchors.is_empty() => ("clear", "joints"),
                Footing::Clear => ("clear", "anchor"),
                Footing::Buried => ("buried", "ground"),
                Footing::Footed(_) if structure.foot(c).is_some() => ("footed", "seam"),
                Footing::Footed(_) => ("footed", "anchor"),
            };
            counts[0] += 1;
            counts[match (class, hold) {
                ("clear", _) => 1,
                ("buried", _) => 2,
                (_, "anchor") => 3,
                _ => 4,
            }] += 1;
            let element = &kind.asset.elements[usize::from(layout.element_of[c])];
            let _ = write!(
                lines,
                "{{\"chunk\":{c},\"instance\":\"{}\",\"asset\":\"{}\",\"element\":\"{}\",\"part\":\"{}\",\"class\":\"{class}\",\"hold\":\"{hold}\",\"deepest\":{deepest:.4},\"shallowest\":{shallowest:.4},\"diameter\":{:.4}",
                instance.id,
                kind.asset.id,
                element.name,
                element.part,
                diameter(&block.points),
            );
            if matches!(footing, Footing::Footed(_)) {
                let part = structure.block(c, &layout.blocks);
                let part_depths: Vec<f32> = part.points.iter().map(|&p| depth_at(p)).collect();
                let under: f32 = (structure.joints.baked().iter().enumerate())
                    .filter(|&(j, joint)| {
                        (joint.a == c || joint.b == Side::Chunk(c)) && structure.under_cut(j)
                    })
                    .map(|(_, joint)| joint.area)
                    .sum();
                let foot = structure.foot(c).map_or(0.0, |j| structure.joints[j].area);
                let seat = (anchors.iter())
                    .map(|joint| depth_at(joint.centroid))
                    .fold(f32::NEG_INFINITY, f32::max);
                let _ = write!(
                    lines,
                    ",\"part_kg\":{:.2},\"part_deepest\":{:.4},\"part_high\":{:.4},\"foot_area\":{foot:.4},\"under_cut_area\":{under:.4},\"seat\":{}",
                    structure.chunks[c].mass,
                    part_depths
                        .iter()
                        .copied()
                        .fold(f32::NEG_INFINITY, f32::max),
                    -part_depths.iter().copied().fold(f32::INFINITY, f32::min),
                    if seat.is_finite() {
                        format!("{seat:.4}")
                    } else {
                        "null".to_owned()
                    },
                );
            }
            lines.push_str("}\n");
        }
        let born = (0..structure.joints.baked().len())
            .filter(|&j| structure.under_cut(j))
            .count();
        let _ = write!(
            lines,
            "{{\"construction\":\"{}\",\"asset\":\"{}\",\"ordinal\":{},\"chunks\":{},\"under\":{},\"clear\":{},\"buried\":{},\"footed_anchor\":{},\"footed_seam\":{},\"born_separated\":{born},\"slope_change\":{:.4}}}",
            instance.id,
            kind.asset.id,
            instance.ordinal,
            layout.chunks.len(),
            counts[0],
            counts[1],
            counts[2],
            counts[3],
            counts[4],
            slope_change(&grid, lo, hi),
        );
        rows.push((instance.ordinal, lines));
    }
    rows.sort_by_key(|(ordinal, _)| *ordinal);
    let bake = std::env::var("OVERMATCH_CONSTRUCTION_BAKE").unwrap_or_default();
    let mut text = format!("{{\"census\":true,\"bake\":\"{bake}\"}}\n");
    for (_, lines) in rows {
        text.push_str(&lines);
        text.push('\n');
    }
    text.push_str("{\"done\":true}\n");
    std::fs::write(&state.path, text)
        .unwrap_or_else(|err| panic!("WALL_RAM_CENSUS {:?}: {err}", state.path));
    state.done = true;
}
