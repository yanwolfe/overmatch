//! The broad-phase peak probe (the game's track physics on loose building pieces, game state only),
//! kept out of the tree and never run: the slice 2 report's one-step peak of about 17,000
//! broad-phase candidates, re-read on today's house heap. It reads `rubble_climb`, which builds
//! only with `dev_ui`. Wire it as the landing report's "How to re-run" says, then:
//!
//! `scripts/serial-cargo test --lib --features dev_ui,bitprobe bp_probe -- --ignored --nocapture`
//!
//! One `BPPEAK {json}` line per start: the straight (full throttle) and the creep (0.3) through
//! `rubble_climb`'s settled house heap, three nudged starts each, as `4cbee357d`'s probe drove them.
//! Per step: Avian's broad-phase candidates and contacts, the moved proxies the broad phase starts
//! from (read at its first set, after the debris thaw) and how many are loose pieces', the pieces
//! thawed (frozen last step, not now), woken (asleep last step, not now), awake and frozen, and the
//! fastest piece.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::rubble_climb::{APPROACH_M, Case, Heap, Mode, live_pieces, settle};
use super::*;
use crate::debris::DebrisPiece;
use crate::debris::freeze::Frozen;
use avian3d::collider_tree::{ColliderTrees, MovedProxies};
use avian3d::collision::broad_phase::BroadPhaseSystems;

const THREADS: usize = 4;
const STRAIGHT_S: usize = 25;
const CREEP_THROTTLE: f32 = 0.3;
const CREEP_S: usize = 40;

#[derive(Resource, Default, Clone, Copy)]
struct Moved {
    proxies: usize,
    piece_proxies: usize,
    piece_bodies: usize,
}

fn read_moved(
    moved: Res<MovedProxies>,
    trees: Res<ColliderTrees>,
    pieces: Query<(), With<DebrisPiece>>,
    mut out: ResMut<Moved>,
) {
    let mut bodies = BTreeSet::new();
    let mut piece_proxies = 0;
    for &key in moved.proxies() {
        if let Some(body) = trees.get_proxy(key).and_then(|proxy| proxy.body) {
            if pieces.contains(body) {
                piece_proxies += 1;
                bodies.insert(body);
            }
        }
    }
    *out = Moved {
        proxies: moved.proxies().len(),
        piece_proxies,
        piece_bodies: bodies.len(),
    };
}

fn nudge(seed: u32) -> Vec3 {
    let spread = |step: f64| ((f64::from(seed) * step).fract() - 0.5) as f32 * 1e-3;
    match seed {
        0 => Vec3::ZERO,
        _ => Vec3::new(spread(0.618_034), 0.0, spread(0.754_878)),
    }
}

#[derive(Clone)]
struct Step {
    tick: usize,
    candidates: u32,
    contacts: u32,
    moved: Moved,
    thawed: usize,
    woken: usize,
    awake: usize,
    frozen: usize,
    fastest: f32,
    hull_z: f32,
}

fn step_json(s: &Step) -> Value {
    json!({
        "tick": s.tick,
        "candidates": s.candidates,
        "contacts": s.contacts,
        "moved_proxies": s.moved.proxies,
        "moved_piece_proxies": s.moved.piece_proxies,
        "moved_piece_bodies": s.moved.piece_bodies,
        "thawed": s.thawed,
        "woken": s.woken,
        "awake": s.awake,
        "frozen": s.frozen,
        "fastest": s.fastest,
        "hull_z": s.hull_z,
    })
}

fn run(creep: bool, seed: u32) -> Value {
    let shift = nudge(seed);
    let label = if creep { "creep" } else { "straight" };
    let (mut bed, site) = settle(&Case {
        label: format!("{label}-{seed}"),
        heap: Heap::House,
        throttle: 1.0,
        offset: shift.x,
        approach_m: APPROACH_M + shift.z,
        mode: Mode::Through,
    });
    bed.app.init_resource::<Moved>();
    bed.app.add_systems(
        avian3d::schedule::PhysicsSchedule,
        read_moved.in_set(BroadPhaseSystems::First),
    );
    let (throttle, seconds) = if creep {
        (CREEP_THROTTLE, CREEP_S)
    } else {
        (1.0, STRAIGHT_S)
    };
    let rear = Side::ALL
        .iter()
        .flat_map(|&side| bed.geom().rest.get(side).iter())
        .map(|&(c, r)| c.x + r)
        .fold(f32::NEG_INFINITY, f32::max);
    let state = |bed: &mut Bed| {
        let world = bed.app.world_mut();
        let frozen: BTreeSet<Entity> = world
            .query_filtered::<Entity, (With<DebrisPiece>, With<Frozen>)>()
            .iter(world)
            .collect();
        let asleep: BTreeSet<Entity> = world
            .query_filtered::<Entity, (With<DebrisPiece>, With<Sleeping>)>()
            .iter(world)
            .collect();
        (frozen, asleep)
    };
    let (mut frozen, mut asleep) = state(&mut bed);
    let frozen_at_start = frozen.len();
    let asleep_at_start = asleep.len();
    let mut steps = Vec::new();
    let begin = 0;
    while bed.hull().position.z + rear > site.far && steps.len() - begin < seconds * TICKS {
        bed.tick(throttle, 0.0);
        bed.pieces = live_pieces(&mut bed);
        let (now_frozen, now_asleep) = state(&mut bed);
        let world = bed.app.world();
        let collision = world.resource::<avian3d::collision::CollisionDiagnostics>();
        steps.push(Step {
            tick: steps.len(),
            candidates: collision.broad_phase_candidates,
            contacts: collision.contact_count,
            moved: *world.resource::<Moved>(),
            thawed: frozen.difference(&now_frozen).count(),
            woken: asleep.difference(&now_asleep).count(),
            awake: bed.awake_pieces().len(),
            frozen: now_frozen.len(),
            fastest: bed.max_piece_speed(),
            hull_z: bed.hull().position.z,
        });
        (frozen, asleep) = (now_frozen, now_asleep);
    }
    let crossed = bed.hull().position.z + rear <= site.far;
    let mut by_candidates: Vec<&Step> = steps.iter().collect();
    by_candidates.sort_by(|a, b| b.candidates.cmp(&a.candidates));
    let peak = by_candidates[0].tick;
    let mean = steps.iter().map(|s| s.candidates as f64).sum::<f64>() / steps.len() as f64;
    let mut sorted: Vec<u32> = steps.iter().map(|s| s.candidates).collect();
    sorted.sort_unstable();
    json!({
        "case": label,
        "seed": seed,
        "nudge_m": [shift.x, shift.z],
        "pieces": bed.pieces.len(),
        "frozen_at_start": frozen_at_start,
        "asleep_at_start": asleep_at_start,
        "crossed": crossed,
        "steps": steps.len(),
        "candidates_mean": mean,
        "candidates_p50": sorted[sorted.len() / 2],
        "candidates_p99": sorted[sorted.len() * 99 / 100],
        "top": by_candidates.iter().take(5).map(|s| step_json(s)).collect::<Vec<_>>(),
        "around_peak": steps[peak.saturating_sub(3)..(peak + 3).min(steps.len())]
            .iter()
            .map(step_json)
            .collect::<Vec<_>>(),
        "thaw_steps": steps.iter().filter(|s| s.thawed > 0).map(step_json).collect::<Vec<_>>(),
    })
}

#[test]
#[ignore = "the broad-phase peak probe, run once on demand"]
fn bp_probe() {
    let jobs: Vec<(bool, u32)> = (0..3)
        .flat_map(|seed| [(false, seed), (true, seed)])
        .collect();
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                while let Some(&(creep, seed)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match std::panic::catch_unwind(|| run(creep, seed)) {
                        Ok(line) => println!("BPPEAK {line}"),
                        Err(cause) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            let text = cause
                                .downcast_ref::<String>()
                                .cloned()
                                .or_else(|| cause.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                                .unwrap_or_default();
                            println!("BPPEAK-FAILED {creep} {seed}: {text}");
                        }
                    }
                }
            });
        }
    });
    assert_eq!(failed.into_inner(), 0, "a start panicked: see BPPEAK-FAILED");
}
