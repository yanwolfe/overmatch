//! #409's re-take (the game's track physics on loose pieces, game state only), kept out of the tree
//! and never run: the scorecard's rubble line, "pile ahead, 0.6 throttle", on three nudged
//! trajectories (the tank's placement moved 0, +0.5 and -0.5 mm along world x and z). Wire it as
//! the landing report's "How to re-run" says, then:
//!
//! `scripts/serial-cargo test --lib --features dev_ui,bitprobe park_probe -- --ignored --nocapture`
//!
//! One `PARK {json}` line per start: `park_on_pieces`'s readings over the 4 s parked, computed as
//! it computes them, and the hull's height over those 4 s: its range, the drift from the first
//! half second to the last, and how often its vertical speed changes sign.

use super::*;

fn run(nudge_mm: f32) -> Value {
    let throttle = 0.6;
    let mut bed = Bed::on_ground(Some(base_ground()), flat());
    let (near, centre) = pile_ahead(&mut bed);
    bed.place(
        Vec3::new(nudge_mm, 0.0, nudge_mm) * 1e-3,
        Quat::IDENTITY,
    );
    bed.start();
    for _ in 0..2 * TICKS {
        bed.tick(0.0, 0.0);
    }
    let begin = bed.hull().position;
    let mut reached = f32::NAN;
    for tick in 0..15 * TICKS {
        bed.tick(throttle, 0.0);
        if bed.hull().position.z < centre {
            reached = tick as f32 * DT;
            break;
        }
    }
    let advanced = near - bed.hull().position.z;
    for _ in 0..2 * TICKS {
        let moving = bed.hull().speed() > crate::track::transmission::park_engage_speed();
        bed.tick(if moving { -1.0 } else { 0.0 }, 0.0);
    }
    bed.app
        .world_mut()
        .entity_mut(bed.tank)
        .insert(SleepingDisabled);
    let (mut ys, mut vys) = (vec![], vec![]);
    let mut piece_speed = 0.0_f32;
    let mut rest_ticks = 0;
    let mut support = vec![];
    for _ in 0..4 * TICKS {
        bed.tick(0.0, 0.0);
        let hull = bed.hull();
        ys.push(hull.position.y - begin.y);
        vys.push(hull.velocity.y);
        piece_speed = piece_speed.max(bed.max_piece_speed());
        rest_ticks += usize::from(bed.balance_at_rest());
        let on_pieces = |f: &&WorldForce| f.body.is_some_and(|b| bed.pieces.contains(&b));
        support.push(
            (bed.world_forces().iter())
                .filter(on_pieces)
                .map(|f| f.force.y)
                .sum::<f32>()
                / bed.weight(),
        );
    }
    let (rise, jitter) = mean_rms(&ys);
    let (_, vy_rms) = mean_rms(&vys);
    let half = TICKS / 2;
    let mean = |s: &[f32]| s.iter().sum::<f32>() / s.len() as f32;
    let sign_changes = vys.windows(2).filter(|w| w[0] * w[1] < 0.0).count();
    json!({
        "nudge_mm": nudge_mm,
        "reached_pile_centre_s": reached,
        "hull_centre_past_near_edge_m": advanced,
        "hull_rise_m": rise,
        "vertical_jitter_rms_m": jitter,
        "vertical_speed_rms_m_s": vy_rms,
        "y_min": ys.iter().copied().fold(f32::INFINITY, f32::min),
        "y_max": ys.iter().copied().fold(f32::NEG_INFINITY, f32::max),
        "y_first_half_s": mean(&ys[..half]),
        "y_last_half_s": mean(&ys[ys.len() - half..]),
        "vy_sign_changes": sign_changes,
        "piece_speed_max_parked_m_s": piece_speed,
        "rest_ticks": rest_ticks,
        "support_from_pieces_share": mean(&support),
        "tank_asleep_capable_end_speed": bed.hull().speed(),
    })
}

#[test]
#[ignore = "#409's re-take, run once on demand"]
fn park_probe() {
    std::thread::scope(|scope| {
        let handles: Vec<_> = [0.0, 0.5, -0.5]
            .map(|nudge| scope.spawn(move || run(nudge)))
            .into_iter()
            .collect();
        for handle in handles {
            println!("PARK {}", handle.join().expect("a start ran"));
        }
    });
}
