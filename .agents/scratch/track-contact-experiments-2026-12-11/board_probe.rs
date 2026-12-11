//! The board probe (the game's track physics on loose building pieces, game state only), kept out
//! of the tree: house_1's lightest timber laid across the right run as the carry probe lays it, in
//! three phases, three nudged starts each (0, +0.5 and -0.5 mm along world x and z):
//! 1. the run parked across the board, held by one end, 4 s;
//!    1b. phase 1 with a piece of the board's section and material that keeps a half or a quarter
//!    of its length and mass;
//! 2. the run parked over the board laid on two of house_1's lightest brick chunks, as the carry
//!    probe's case (c) lays them across, 4 s;
//! 3. the creeping pivot over the board, held by one end: the carry probe's 2 s at rest, then 8 s of
//!    its neutral pivot.
//!
//! Wire it as the experiments report's "How to re-run" says, then:
//!
//! `scripts/serial-cargo test --lib --features dev_ui,bitprobe board_probe -- --ignored --nocapture`
//!
//! One `BOARD {json}` line per tick: the board's velocity and its pressed end's, its deepest sink
//! into anything but the tank, each of its pairs but the tank's as the solver started the step
//! (per manifold, its points and how many started warm), the run's law spring on it, and the belt's
//! speed.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::avian_ext::compliance::Laws;
use crate::track::contact::soft_run::SoftRun;
use crate::track::contact::stop_contacts::BeltFace;
use crate::track::sim::TrackDrive;

const THREADS: usize = 4;
const NUDGES_MM: [f32; 3] = [0.0, 0.5, -0.5];
/// Phase 1b's pieces: a name and the share of the board's length and mass each keeps.
const PIECES: [(&str, f32); 2] = [("half", 0.5), ("quarter", 0.25)];

#[derive(Clone, Copy)]
struct Job {
    phase: u8,
    /// The laid piece: the board itself, or one of [`PIECES`] (phase 1b).
    piece: Option<(&'static str, f32)>,
    nudge_mm: f32,
}

/// The board's pairs but the tank's, read between the narrow phase and the solver: what each
/// touches and, per manifold, its points and how many hold a warm-start impulse.
#[derive(Resource)]
struct Watch {
    board: Entity,
    tank: Entity,
    bricks: Vec<Entity>,
    pairs: Vec<(&'static str, Vec<[usize; 2]>)>,
}

fn watch(mut watch: ResMut<Watch>, graph: Res<ContactGraph>) {
    let (board, tank, bricks) = (watch.board, watch.tank, watch.bricks.clone());
    watch.pairs = (graph.contact_pairs_with(board))
        .filter(|pair| pair.body1 != Some(tank) && pair.body2 != Some(tank))
        .map(|pair| {
            let other = if pair.collider1 == board {
                pair.collider2
            } else {
                pair.collider1
            };
            let with = if bricks.contains(&other) {
                "brick"
            } else {
                "ground"
            };
            let manifolds = (pair.manifolds.iter())
                .map(|m| {
                    let warm = m.points.iter();
                    [
                        m.points.len(),
                        warm.filter(|p| p.warm_start_normal_impulse != 0.0).count(),
                    ]
                })
                .collect();
            (with, manifolds)
        })
        .collect();
}

fn kind_of(id: &str) -> std::sync::Arc<crate::construction::ConstructionKind> {
    crate::construction::tests::shipped_library()
        .get(id)
        .expect("a shipped construction")
        .clone()
}

fn run(job: Job) {
    let house = kind_of("house_1");
    let lightest = Laid::lightest(&house);
    let board = (lightest.iter())
        .find(|l| l.material == "Wood")
        .expect("house_1 bakes timber");
    let side = Side::Right;
    let mut bed = resting_on_flat();
    let (under, _) = middle_station(&bed, side);
    let nudge = Vec3::new(job.nudge_mm, 0.0, job.nudge_mm) * 1e-3;
    let under = under + nudge;
    let outboard = side.sign() * Vec3::X;
    let share = job.piece.map_or(1.0, |(_, share)| share);
    let (long, mass) = (board.long * share, board.mass * share);
    // The carry probe's placement, across, in its float order: supports first, then the board.
    let size = Vec3::new(long, board.height, board.short);
    let mut bricks = Vec::new();
    let mut lift = 0.0;
    if job.phase == 2 {
        let masonry = (lightest.iter())
            .find(|l| l.material == "Brick")
            .expect("house_1 bakes brick");
        let block = Vec3::new(masonry.short, masonry.height, masonry.long);
        for k in [0.5, 1.5] {
            let at = under + outboard * masonry.short * k + Vec3::Y * masonry.height / 2.0;
            bricks.push(bed.spawn_loose(at, block, masonry.mass, masonry.friction));
        }
        lift = masonry.height + 0.001;
    }
    let centre = under + outboard * long / 2.0 + Vec3::Y * (lift + board.height / 2.0);
    let piece = bed.spawn_loose(centre, size, mass, board.friction);
    let world = bed.app.world_mut();
    let run = (world
        .query_filtered::<(Entity, &BeltFace), With<SoftRun>>()
        .iter(world))
    .find(|(_, face)| face.side == side)
    .map(|(run, _)| run)
    .expect("a tank hangs a run on each side");
    (bed.app.world_mut().entity_mut(bed.tank)).insert(SleepingDisabled);
    bed.app.insert_resource(Watch {
        board: piece,
        tank: bed.tank,
        bricks: bricks.clone(),
        pairs: Vec::new(),
    });
    bed.app.add_systems(
        PhysicsSchedule,
        watch
            .after(PhysicsStepSystems::NarrowPhase)
            .before(PhysicsStepSystems::Solver),
    );
    // The board's pressed end in its own frame: the inboard end face's centre.
    let end_local = Vec3::new(-side.sign() * long / 2.0, 0.0, 0.0);
    let seconds = if job.phase == 3 { 10 } else { 4 };
    let label = match job.piece {
        None => format!("phase{} {:+.1}", job.phase, job.nudge_mm),
        Some((name, _)) => format!("phase{}b {name} {:+.1}", job.phase, job.nudge_mm),
    };
    for tick in 0..seconds * TICKS {
        let pivoting = job.phase == 3 && tick >= 2 * TICKS;
        bed.tick(0.0, if pivoting { 1.0 } else { 0.0 });
        let world = bed.app.world();
        let laws = world.resource::<Laws>();
        let graph = world.resource::<ContactGraph>();
        let (mut spring, mut run_manifolds, mut run_points) = (0.0_f32, 0, 0);
        for pair in graph.contact_pairs_with(run) {
            if (pair.collider1 != piece && pair.collider2 != piece) || !pair.is_touching() {
                continue;
            }
            for (index, manifold) in pair.manifolds.iter().enumerate() {
                let Some(law) = laws.get(pair.contact_id, index) else {
                    continue;
                };
                run_manifolds += 1;
                run_points += manifold.points.len();
                spring += (manifold.points.iter())
                    .map(|p| law.stiffness * (p.penetration + law.rest).max(0.0))
                    .sum::<f32>();
            }
        }
        let mut sink = 0.0_f32;
        for pair in graph.contact_pairs_with(piece) {
            if pair.body1 != Some(bed.tank) && pair.body2 != Some(bed.tank) {
                let points = pair.manifolds.iter().flat_map(|m| &m.points);
                sink = points.fold(sink, |sink, point| sink.max(point.penetration));
            }
        }
        let v = world
            .get::<LinearVelocity>(piece)
            .expect("a dynamic body")
            .0;
        let w = world
            .get::<AngularVelocity>(piece)
            .expect("a dynamic body")
            .0;
        let q = world.get::<Rotation>(piece).expect("a dynamic body").0;
        let p = world.get::<Position>(piece).expect("a dynamic body").0;
        let end = v + w.cross(q * end_local);
        let brick_speed = (bricks.iter())
            .map(|&b| {
                world
                    .get::<LinearVelocity>(b)
                    .expect("a dynamic body")
                    .0
                    .length()
            })
            .fold(0.0_f32, f32::max);
        let drive = world.get::<TrackDrive>(bed.tank).expect("a driving tank");
        let pairs = &world.resource::<Watch>().pairs;
        println!(
            "BOARD {}",
            json!({
                "case": label, "t": tick, "thick": board.height, "long": long, "mass": mass,
                "v": v.to_array(), "end": end.to_array(), "y": p.y,
                "end_y": (p + q * end_local).y,
                "sink": sink, "spring": spring,
                "run": [run_manifolds, run_points],
                "pairs": pairs, "brick_speed": brick_speed,
                "belt": drive.sides[side.index()].speed,
            })
        );
    }
}

#[test]
#[ignore = "the board probe, run once on demand"]
fn board_probe() {
    let mut jobs = Vec::new();
    for phase in [1, 2, 3] {
        for nudge_mm in NUDGES_MM {
            jobs.push(Job {
                phase,
                piece: None,
                nudge_mm,
            });
        }
    }
    for piece in PIECES {
        for nudge_mm in NUDGES_MM {
            jobs.push(Job {
                phase: 1,
                piece: Some(piece),
                nudge_mm,
            });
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
                        let name = job.piece.map_or("board", |(name, _)| name);
                        println!("BOARD-FAILED phase{} {name} {}", job.phase, job.nudge_mm);
                    }
                }
            });
        }
    });
    assert_eq!(failed.into_inner(), 0, "a run panicked: see BOARD-FAILED");
}
