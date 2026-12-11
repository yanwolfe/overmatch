//! The carry probe (the game's track physics on loose building pieces, game state only): the carry
//! guard's loop run wider, once, kept out of the tree. Wire it as the landing report's "How to
//! re-run" says, then:
//!
//! `scripts/serial-cargo test --lib --features dev_ui,bitprobe carry_probe::carry_probe -- --ignored --nocapture`
//!
//! One `CARRY {json}` line per run: (a) house_1's and hall_1's lightest chunk of each material, (b)
//! fir_1's lightest, (c) house_1's board laid across two of its masonry chunks; both bearings,
//! three nudged starts each (0, +0.5 mm, -0.5 mm along world x and z). `carry_probe::carry_trace`
//! is its per-tick trace of the cases its job list names.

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
    /// Index into `Laid::lightest(kind)`.
    which: usize,
    bearing: Bearing,
    nudge_mm: f32,
    /// (c): the piece lies across two of house_1's masonry chunks.
    on_masonry: bool,
}

fn kind_of(id: &str) -> std::sync::Arc<crate::construction::ConstructionKind> {
    crate::construction::tests::shipped_library()
        .get(id)
        .expect("a shipped construction")
        .clone()
}

/// Per tick of the subject piece.
struct Tick {
    bears: bool,
    speed: f32,
    sink: f32,
    belt: f32,
    y: f32,
}

fn run(job: Job) -> Value {
    let kind = kind_of(job.kind);
    let laid = Laid::lightest(&kind).swap_remove(job.which);
    let side = Side::Right;
    let mut bed = resting_on_flat();
    let (under, footprint) = middle_station(&bed, side);
    let nudge = Vec3::new(job.nudge_mm, 0.0, job.nudge_mm) * 1e-3;
    let under = under + nudge;
    let outboard = side.sign() * Vec3::X;
    // The board's length direction and its near end's offset from the station's middle.
    let (along_dir, size) = match job.bearing {
        Bearing::Along => (Vec3::Z, Vec3::new(laid.short, laid.height, laid.long)),
        Bearing::Across => (outboard, Vec3::new(laid.long, laid.height, laid.short)),
    };
    let mut supports = Vec::new();
    let mut lift = 0.0;
    if job.on_masonry {
        let house = kind_of("house_1");
        let masonry = Laid::lightest(&house)
            .into_iter()
            .find(|l| l.material == "Brick")
            .expect("house_1 bakes brick");
        // Each block's short side along the board, its long side across it.
        let block = match job.bearing {
            Bearing::Along => Vec3::new(masonry.long, masonry.height, masonry.short),
            Bearing::Across => Vec3::new(masonry.short, masonry.height, masonry.long),
        };
        let offsets = match job.bearing {
            Bearing::Along => [-0.5, 0.5],
            Bearing::Across => [0.5, 1.5],
        };
        for k in offsets {
            let at = under + along_dir * masonry.short * k + Vec3::Y * masonry.height / 2.0;
            supports.push(bed.spawn_loose(at, block, masonry.mass, masonry.friction));
        }
        lift = masonry.height + 0.001;
    }
    let centre = match job.bearing {
        Bearing::Along => under,
        Bearing::Across => under + outboard * laid.long / 2.0,
    } + Vec3::Y * (lift + laid.height / 2.0);
    let piece = bed.spawn_loose(centre, size, laid.mass, laid.friction);
    let world = bed.app.world_mut();
    let run = (world
        .query_filtered::<(Entity, &BeltFace), With<SoftRun>>()
        .iter(world))
    .find(|(_, face)| face.side == side)
    .map(|(run, _)| run)
    .expect("a tank hangs a run on each side");
    (bed.app.world_mut().entity_mut(bed.tank)).insert(SleepingDisabled);
    let mut ticks = Vec::new();
    let mut support_peak = vec![0.0_f32; supports.len()];
    for tick in 0..10 * TICKS {
        let pivoting = tick >= 2 * TICKS;
        bed.tick(0.0, if pivoting { 1.0 } else { 0.0 });
        let world = bed.app.world();
        let laws = world.resource::<Laws>();
        let graph = world.resource::<ContactGraph>();
        let bears = (graph.contact_pairs_with(run))
            .filter(|pair| pair.collider1 == piece || pair.collider2 == piece)
            .any(|pair| {
                (0..pair.manifolds.len()).any(|index| {
                    (laws.get(pair.contact_id, index)).is_some_and(|law| law.stiffness > 0.0)
                })
            });
        let mut sink = 0.0_f32;
        for pair in graph.contact_pairs_with(piece) {
            if pair.body1 != Some(bed.tank) && pair.body2 != Some(bed.tank) {
                let points = pair.manifolds.iter().flat_map(|m| &m.points);
                sink = points.fold(sink, |sink, point| sink.max(point.penetration));
            }
        }
        for (k, &s) in supports.iter().enumerate() {
            let v = world.get::<LinearVelocity>(s).expect("a dynamic body").0.length();
            support_peak[k] = support_peak[k].max(v);
        }
        let drive = world.get::<TrackDrive>(bed.tank).expect("a driving tank");
        ticks.push(Tick {
            bears,
            speed: world.get::<LinearVelocity>(piece).expect("a dynamic body").0.length(),
            sink,
            belt: drive.sides[side.index()].speed.abs(),
            y: world.get::<Position>(piece).expect("a dynamic body").0.y,
        });
    }
    let rest = 2 * TICKS;
    let max = |range: std::ops::Range<usize>, key: &dyn Fn(&Tick) -> f32| {
        ticks[range].iter().map(key).fold(0.0_f32, f32::max)
    };
    let (peak_tick, peak) = (rest..ticks.len())
        .map(|t| (t, ticks[t].speed))
        .fold((rest, 0.0_f32), |a, b| if b.1 > a.1 { b } else { a });
    let releases: Vec<usize> = (1..ticks.len())
        .filter(|&t| ticks[t - 1].bears && !ticks[t].bears)
        .collect();
    // The throw step: of the peak's tick and the two before it, the one adding the most speed.
    let throw = (peak_tick.saturating_sub(2)..=peak_tick)
        .filter(|&t| t > 0)
        .max_by(|&a, &b| {
            let gain = |t: usize| ticks[t].speed - ticks[t - 1].speed;
            gain(a).total_cmp(&gain(b))
        })
        .unwrap_or(peak_tick);
    let at_end = bed
        .app
        .world()
        .get::<Position>(piece)
        .expect("a dynamic body")
        .0;
    json!({
        "kind": job.kind,
        "material": laid.material,
        "mass_kg": laid.mass,
        "size_m": [laid.height, laid.short, laid.long],
        "bearing": format!("{:?}", job.bearing),
        "on_masonry": job.on_masonry,
        "nudge_mm": job.nudge_mm,
        "footprint_m": [footprint.x, footprint.y],
        "borne": ticks.iter().any(|t| t.bears),
        "borne_ticks": ticks.iter().filter(|t| t.bears).count(),
        "peak_rest": max(0..rest, &|t| t.speed),
        "peak_pivot": peak,
        "peak_tick": peak_tick,
        "belt": max(rest..ticks.len(), &|t| t.belt),
        "sink_rest": max(0..rest, &|t| t.sink),
        "sink_pivot": max(rest..ticks.len(), &|t| t.sink),
        "releases": releases,
        "throw_tick": throw,
        "throw_is_release": releases.contains(&throw),
        "throw_gain": ticks[throw].speed - ticks[throw.max(1) - 1].speed,
        "moved_m": (at_end - centre).with_y(0.0).length(),
        "y_end": at_end.y,
        "y_min": ticks.iter().map(|t| t.y).fold(f32::INFINITY, f32::min),
        "support_peaks": support_peak,
    })
}

/// One `TRACE {json}` line per tick of `job` over `seconds` (2 s at rest, then the pivot): the
/// piece in the hull frame, its velocity there, and every manifold it holds: with what, the run
/// face it is read on, its normal leaving the other body (hull frame), its points' penetrations and
/// normal impulses, its friction impulse and its law.
fn trace(job: Job, seconds: usize) {
    use crate::track::contact::bump_stop::BumpStop;
    let label = format!(
        "{} {} {:?} {:+.1}",
        job.kind, job.which, job.bearing, job.nudge_mm
    );
    let kind = kind_of(job.kind);
    let laid = Laid::lightest(&kind).swap_remove(job.which);
    let side = Side::Right;
    let mut bed = resting_on_flat();
    let (under, footprint) = middle_station(&bed, side);
    let under = under + Vec3::new(job.nudge_mm, 0.0, job.nudge_mm) * 1e-3;
    let outboard = side.sign() * Vec3::X;
    let (size, centre) = match job.bearing {
        Bearing::Along => (Vec3::new(laid.short, laid.height, laid.long), under),
        Bearing::Across => (
            Vec3::new(laid.long, laid.height, laid.short),
            under + outboard * laid.long / 2.0,
        ),
    };
    let centre = centre + Vec3::Y * laid.height / 2.0;
    let piece = bed.spawn_loose(centre, size, laid.mass, laid.friction);
    let world = bed.app.world_mut();
    let run = (world
        .query_filtered::<(Entity, &BeltFace), With<SoftRun>>()
        .iter(world))
    .find(|(_, face)| face.side == side)
    .map(|(run, _)| run)
    .expect("a tank hangs a run on each side");
    (bed.app.world_mut().entity_mut(bed.tank)).insert(SleepingDisabled);
    let start = bed.hull();
    let under_local = start.rotation.inverse() * (under - start.position);
    println!(
        "TRACE-HEAD {}",
        json!({
            "case": label, "size_m": [size.x, size.y, size.z], "mass_kg": laid.mass,
            "under_hull_m": [under_local.x, under_local.y, under_local.z],
            "footprint_m": [footprint.x, footprint.y], "outboard_x": outboard.x,
        })
    );
    for tick in 0..seconds * TICKS {
        let pivoting = tick >= 2 * TICKS;
        bed.tick(0.0, if pivoting { 1.0 } else { 0.0 });
        let world = bed.app.world();
        let hull = bed.hull();
        let to_hull = hull.rotation.inverse();
        let soft = world.get::<SoftRun>(run).expect("a run");
        let laws = world.resource::<Laws>();
        let graph = world.resource::<ContactGraph>();
        let mut manifolds = Vec::new();
        for pair in graph.contact_pairs_with(piece) {
            let piece_first = pair.collider1 == piece;
            let other = if piece_first { pair.collider2 } else { pair.collider1 };
            let with = if other == run {
                "run"
            } else if world.get::<BumpStop>(other).is_some() {
                "stop"
            } else if pair.body1 == Some(bed.tank) || pair.body2 == Some(bed.tank) {
                "tank"
            } else if bed.pieces.contains(&other) {
                "piece"
            } else {
                "ground"
            };
            // The normal leaves collider 1; turn it to leave the other body, toward the piece.
            let leaving_other = if piece_first { -1.0 } else { 1.0 };
            for (index, manifold) in pair.manifolds.iter().enumerate() {
                let normal = to_hull * (leaving_other * manifold.normal);
                let face = (other == run).then(|| format!("{:?}", soft.facing(normal)));
                let law = laws.get(pair.contact_id, index);
                let friction: Vec3 = (manifold.points.iter())
                    .map(|p| p.warm_start_tangent_impulse)
                    .sum();
                manifolds.push(json!({
                    "with": with, "face": face,
                    "n": [normal.x, normal.y, normal.z],
                    "pen": manifold.points.iter().map(|p| p.penetration).collect::<Vec<_>>(),
                    "imp": manifold.points.iter().map(|p| p.normal_impulse).collect::<Vec<_>>(),
                    "fric": (to_hull * friction).to_array(),
                    "law": law.map(|l| [l.stiffness, l.damping, l.rest]),
                    "touching": pair.is_touching(),
                }));
            }
        }
        let p = world.get::<Position>(piece).expect("a dynamic body").0;
        let v = world.get::<LinearVelocity>(piece).expect("a dynamic body").0;
        let w = world.get::<AngularVelocity>(piece).expect("a dynamic body").0;
        let q = world.get::<Rotation>(piece).expect("a dynamic body").0;
        let local = to_hull * (p - hull.position);
        let long_axis = to_hull * (q * Vec3::X);
        let drive = world.get::<TrackDrive>(bed.tank).expect("a driving tank");
        println!(
            "TRACE {}",
            json!({
                "case": label, "t": tick,
                "p": local.to_array(), "v": (to_hull * v).to_array(), "speed": v.length(),
                "w": (to_hull * w).to_array(), "x_axis": long_axis.to_array(),
                "hull_y": hull.position.y, "belt": drive.sides[side.index()].speed,
                "m": manifolds,
            })
        );
    }
}

#[test]
#[ignore = "the carry trace, run once on demand"]
fn carry_trace() {
    let index = |kind: &str, material: &str| {
        Laid::lightest(&kind_of(kind))
            .iter()
            .position(|l| l.material == material)
            .expect("the material bakes")
    };
    let job = |kind: &'static str, material: &str, bearing, nudge_mm| Job {
        kind,
        which: index(kind, material),
        bearing,
        nudge_mm,
        on_masonry: false,
    };
    let jobs = [
        job("hall_1", "Brick", Bearing::Along, 0.0),
        job("house_1", "Brick", Bearing::Along, 0.0),
        job("house_1", "Brick", Bearing::Across, 0.0),
        job("house_1", "Brick", Bearing::Across, 0.5),
    ];
    std::thread::scope(|scope| {
        for job in jobs {
            scope.spawn(move || trace(job, 18));
        }
    });
}

#[test]
#[ignore = "the carry probe, run once on demand"]
fn carry_probe() {
    let mut jobs = Vec::new();
    for (kind, on_masonry) in [("house_1", false), ("hall_1", false), ("fir_1", false)] {
        for which in 0..Laid::lightest(&kind_of(kind)).len() {
            for bearing in [Bearing::Along, Bearing::Across] {
                for nudge_mm in NUDGES_MM {
                    jobs.push(Job {
                        kind,
                        which,
                        bearing,
                        nudge_mm,
                        on_masonry,
                    });
                }
            }
        }
    }
    let board = Laid::lightest(&kind_of("house_1"))
        .iter()
        .position(|l| l.material == "Wood")
        .expect("house_1 bakes timber");
    for bearing in [Bearing::Along, Bearing::Across] {
        for nudge_mm in NUDGES_MM {
            jobs.push(Job {
                kind: "house_1",
                which: board,
                bearing,
                nudge_mm,
                on_masonry: true,
            });
        }
    }
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                while let Some(&job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match std::panic::catch_unwind(|| run(job)) {
                        Ok(line) => println!("CARRY {line}"),
                        Err(cause) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            let text = cause
                                .downcast_ref::<String>()
                                .cloned()
                                .or_else(|| cause.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                                .unwrap_or_default();
                            println!("CARRY-FAILED {} {}: {text}", job.kind, job.which);
                        }
                    }
                }
            });
        }
    });
    assert_eq!(failed.into_inner(), 0, "a run panicked: see CARRY-FAILED");
}
