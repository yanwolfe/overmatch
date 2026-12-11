//! The hand-off probe (the game's track physics on loose building pieces, game state only), kept
//! out of the tree: the carry probe's masonry runs (house_1's and hall_1's lightest brick chunk,
//! both bearings, three nudged starts) held for 16 s, 2 s at rest and then 14 s of the neutral
//! pivot, so each piece reaches the run's rear end, where the landing trace saw K1's hop. The carry
//! probe's 10 s window ends as the hop begins.
//!
//! Wire it as the experiments report's "How to re-run" says, then:
//!
//! `scripts/serial-cargo test --lib --features dev_ui,bitprobe handoff_probe -- --ignored --nocapture`
//!
//! One `HANDOFF {json}` line per tick: the piece's speed and vertical speed, its place along the
//! run in the hull's frame, whether the run bears it by a law, the law's spring, and its ground
//! pairs as the solver started the step (manifolds, points, points warm).

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::avian_ext::compliance::Laws;
use crate::track::contact::soft_run::SoftRun;
use crate::track::contact::stop_contacts::BeltFace;
use crate::track::sim::TrackDrive;

const THREADS: usize = 4;
const NUDGES_MM: [f32; 3] = [0.0, 0.5, -0.5];

#[derive(Clone, Copy)]
struct Job {
    kind: &'static str,
    bearing: Bearing,
    nudge_mm: f32,
}

/// The piece's pairs but the tank's, between the narrow phase and the solver: manifolds, points,
/// points holding a warm-start impulse.
#[derive(Resource)]
struct Watch {
    piece: Entity,
    tank: Entity,
    ground: [usize; 3],
}

fn watch(mut watch: ResMut<Watch>, graph: Res<ContactGraph>) {
    let (piece, tank) = (watch.piece, watch.tank);
    let mut ground = [0; 3];
    for pair in graph.contact_pairs_with(piece) {
        if pair.body1 == Some(tank) || pair.body2 == Some(tank) {
            continue;
        }
        ground[0] += pair.manifolds.len();
        for manifold in &pair.manifolds {
            ground[1] += manifold.points.len();
            ground[2] += (manifold.points.iter())
                .filter(|p| p.warm_start_normal_impulse != 0.0)
                .count();
        }
    }
    watch.ground = ground;
}

fn run(job: Job) {
    let kind = crate::construction::tests::shipped_library()
        .get(job.kind)
        .expect("a shipped construction")
        .clone();
    let laid = (Laid::lightest(&kind).into_iter())
        .find(|l| l.material == "Brick")
        .expect("the construction bakes brick");
    let side = Side::Right;
    let mut bed = resting_on_flat();
    let (under, _) = middle_station(&bed, side);
    let under = under + Vec3::new(job.nudge_mm, 0.0, job.nudge_mm) * 1e-3;
    let outboard = side.sign() * Vec3::X;
    let size = match job.bearing {
        Bearing::Along => Vec3::new(laid.short, laid.height, laid.long),
        Bearing::Across => Vec3::new(laid.long, laid.height, laid.short),
    };
    let centre = match job.bearing {
        Bearing::Along => under,
        Bearing::Across => under + outboard * laid.long / 2.0,
    } + Vec3::Y * (0.0 + laid.height / 2.0);
    let piece = bed.spawn_loose(centre, size, laid.mass, laid.friction);
    let world = bed.app.world_mut();
    let run = (world
        .query_filtered::<(Entity, &BeltFace), With<SoftRun>>()
        .iter(world))
    .find(|(_, face)| face.side == side)
    .map(|(run, _)| run)
    .expect("a tank hangs a run on each side");
    (bed.app.world_mut().entity_mut(bed.tank)).insert(SleepingDisabled);
    bed.app.insert_resource(Watch {
        piece,
        tank: bed.tank,
        ground: [0; 3],
    });
    bed.app.add_systems(
        PhysicsSchedule,
        watch
            .after(PhysicsStepSystems::NarrowPhase)
            .before(PhysicsStepSystems::Solver),
    );
    let label = format!("{} {:?} {:+.1}", job.kind, job.bearing, job.nudge_mm);
    for tick in 0..16 * TICKS {
        let pivoting = tick >= 2 * TICKS;
        bed.tick(0.0, if pivoting { 1.0 } else { 0.0 });
        let world = bed.app.world();
        let laws = world.resource::<Laws>();
        let graph = world.resource::<ContactGraph>();
        let (mut bears, mut spring) = (false, 0.0_f32);
        for pair in graph.contact_pairs_with(run) {
            if pair.collider1 != piece && pair.collider2 != piece {
                continue;
            }
            for (index, manifold) in pair.manifolds.iter().enumerate() {
                if let Some(law) = laws.get(pair.contact_id, index) {
                    bears |= law.stiffness > 0.0;
                    spring += (manifold.points.iter())
                        .map(|p| law.stiffness * (p.penetration + law.rest).max(0.0))
                        .sum::<f32>();
                }
            }
        }
        let hull = bed.hull();
        let p = world.get::<Position>(piece).expect("a dynamic body").0;
        let v = world
            .get::<LinearVelocity>(piece)
            .expect("a dynamic body")
            .0;
        let local = hull.rotation.inverse() * (p - hull.position);
        let drive = world.get::<TrackDrive>(bed.tank).expect("a driving tank");
        println!(
            "HANDOFF {}",
            json!({
                "case": label, "t": tick, "thick": laid.height,
                "speed": v.length(), "vy": v.y, "z": local.z,
                "bears": bears, "spring": spring,
                "ground": world.resource::<Watch>().ground,
                "belt": drive.sides[side.index()].speed,
            })
        );
    }
}

#[test]
#[ignore = "the hand-off probe, run once on demand"]
fn handoff_probe() {
    let mut jobs = Vec::new();
    for kind in ["house_1", "hall_1"] {
        for bearing in [Bearing::Along, Bearing::Across] {
            for nudge_mm in NUDGES_MM {
                jobs.push(Job {
                    kind,
                    bearing,
                    nudge_mm,
                });
            }
        }
    }
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                while let Some(&job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if std::panic::catch_unwind(|| run(job)).is_err() {
                        failed.fetch_add(1, Ordering::Relaxed);
                        println!(
                            "HANDOFF-FAILED {} {:?} {}",
                            job.kind, job.bearing, job.nudge_mm
                        );
                    }
                }
            });
        }
    });
    assert_eq!(failed.into_inner(), 0, "a run panicked: see HANDOFF-FAILED");
}
