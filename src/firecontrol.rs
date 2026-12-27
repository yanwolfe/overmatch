//! Fire control: how high the bore must stand over the line of sight for a round to come back down
//! onto it at the set range, and the lay that takes for a sight hung beside the bore ([`lay`]).
//!
//! With air drag there is no closed form, so this is the real-world *range table*: we fire the
//! round's trajectory — off `ballistics`' shared flight kernel, so the solution matches the actual
//! shell — at a sweep of launch angles, record where each lands, and invert that to a
//! `range → angle` lookup. Each round gets its own, swept once per process as far as a sight's scale
//! for it runs and shared by every weapon that fires it under such a scale; the draggy coax needs far
//! more superelevation than the 88 at equal range, which *is* the per-ammo ballistic scale on a real
//! sight.

use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use crate::aim::AimCommit;
use crate::ballistics::freeflight_step;
use crate::flow::MatchResourceExt;
use crate::state::GameplaySet;
use crate::tank::{Controlled, TankViews, controlled_one};

pub mod lay;

/// The range (m) the player has set on the sight. Ranging is a *skill*: the player estimates it and
/// turns the wheel in the optic; set wrong, the shot falls short or long. It is the player's private
/// view (ADR-0037): the gun is sent a point with the superelevation already in it (`aim::laying`).
#[derive(Resource)]
pub struct Ranging {
    pub range: f32,
}

impl Default for Ranging {
    fn default() -> Self {
        Self {
            range: crate::sight::look::get().range_at_start_m.0,
        }
    }
}

/// A round's precomputed range table: ascending `(range_m, superelevation_rad)` rows, built once per
/// speed, drag and scale end, and shared by every tank whose sight reads it.
#[derive(Clone)]
pub struct RangeTable {
    /// `(range, superelevation)`, ascending by range. Monotonic by construction: only the rising
    /// (direct-fire) branch is kept, so a binary-free linear scan interpolates cleanly.
    points: Arc<[(f32, f32)]>,
}

impl RangeTable {
    /// The table for a scale that ends at `end_m`, resolved synchronously from round data. The
    /// process-wide cache retains immutable rows across worlds and spawns; neither asset readiness nor
    /// tank identity affects the solution.
    pub fn for_weapon(speed: f32, drag_k: f32, end_m: f32) -> Self {
        static TABLES: LazyLock<Mutex<HashMap<[u32; 3], Arc<[(f32, f32)]>>>> =
            LazyLock::new(|| Mutex::new(HashMap::new()));
        let mut tables = TABLES.lock().expect("range table cache lock poisoned");
        // Hold the lock through the sweep so concurrent spawns also build each key only once.
        let points = tables
            .entry([speed, drag_k, end_m].map(f32::to_bits))
            .or_insert_with(|| Self::sweep(speed, drag_k, end_m).points);
        Self {
            points: Arc::clone(points),
        }
    }

    /// Build by sweeping launch angles, simulating each shot with `ballistics`' flight kernel, and
    /// keeping `(range, angle)` along the rising (direct-fire) branch — so the predicted range matches
    /// where the live shell lands. `drag_k` (1/m) is the round's own
    /// ([`crate::rounds::Round::drag_k`]), the value its shell flies on. Stops at the first row past
    /// `end_m`, or short of it at the round's max range (where range stops increasing).
    fn sweep(speed: f32, drag_k: f32, end_m: f32) -> Self {
        const DT: f32 = 0.005; // Resolution (s): finer than the shell's own tick
        const ANGLE_STEP: f32 = 0.000_2; // Resolution: ~0.01°, fine near flat fire
        const MAX_ANGLE: f32 = std::f32::consts::FRAC_PI_4; // past 45° range only falls

        let mut points = Vec::new();
        let mut angle = 0.0;
        let mut last_range = 0.0;
        while angle <= MAX_ANGLE && last_range < end_m {
            let range = simulate_range(speed, angle, drag_k, DT);
            if range < last_range {
                break; // past the max-range angle — keep only the direct-fire branch
            }
            points.push((range, angle));
            last_range = range;
            angle += ANGLE_STEP;
        }
        Self {
            points: points.into(),
        }
    }

    /// The farthest range solved (m): past the scale's end, or the round's own reach short of it.
    pub fn reach(&self) -> f32 {
        self.points.last().map_or(0.0, |&(range, _)| range)
    }

    /// Superelevation (rad) to lob over the line of sight for a target at `range` (m). Linear
    /// interpolation between rows. A range past [`Self::reach`] gets the last row's angle, too little
    /// for it: the sight's wheel stops at the scale's end, and a script's range is refused past the
    /// table (`net::harness`).
    pub fn superelevation(&self, range: f32) -> f32 {
        let Some(&(first_range, first_angle)) = self.points.first() else {
            return 0.0;
        };
        if range <= first_range {
            return first_angle;
        }
        for w in self.points.windows(2) {
            let (r0, a0) = w[0];
            let (r1, a1) = w[1];
            if range <= r1 {
                return a0 + (a1 - a0) * (range - r0) / (r1 - r0);
            }
        }
        self.points.last().map_or(0.0, |&(_, a)| a)
    }

    /// How far (m) a round laid for a place `range` m off flies over the straight line to that place,
    /// `along` m down it: launched at that place's angle, by then it has dropped by its angle for
    /// `along`. Nothing past [`Self::reach`], where the sky lies: it has a direction and no range.
    pub(crate) fn rise(&self, range: f32, along: f32) -> f32 {
        if range > self.reach() && std::env::var("MUTANT").as_deref() != Ok("sky") {
            return 0.0;
        }
        along * (self.superelevation(range) - self.superelevation(along))
    }

    /// A table that lobs by `theta` at every range — one row, so the clamp at either end of the scan
    /// returns it. Lets a test hold the superelevation as a known constant instead of reading one
    /// off a swept ballistic table.
    #[cfg(test)]
    pub(crate) fn test_fixed(theta: f32) -> Self {
        Self {
            points: Arc::from([(0.0, theta)]),
        }
    }

    /// A table over explicit ascending `(range, superelevation)` rows — for a test whose subject is
    /// how the superelevation VARIES with range (a sight's tick spacing), where the one-row
    /// [`Self::test_fixed`] would collapse every graduation onto one angle.
    #[cfg(test)]
    pub(crate) fn test_rows(rows: &[(f32, f32)]) -> Self {
        Self {
            points: Arc::from(rows),
        }
    }
}

/// Simulate one shot in the vertical plane: launch at `angle` above horizontal at `speed`, step the
/// shared flight kernel until it falls back to firing height (descending through `y = 0`), and return
/// the horizontal distance at that crossing (interpolated across the final step). Gravity brings
/// every admitted round down, so the flight ends.
fn simulate_range(speed: f32, angle: f32, k: f32, dt: f32) -> f32 {
    let (s, c) = angle.sin_cos();
    let mut vel = Vec3::new(speed * c, speed * s, 0.0);
    let mut pos = Vec3::ZERO;
    loop {
        let next_vel = freeflight_step(vel, k, dt);
        let next_pos = pos + next_vel * dt;
        if next_pos.y <= 0.0 && next_vel.y < 0.0 {
            // Interpolate the exact horizontal distance where the path crossed firing height.
            let span = pos.y - next_pos.y;
            let frac = if span > 0.0 { pos.y / span } else { 0.0 };
            return pos.x + (next_pos.x - pos.x) * frac;
        }
        vel = next_vel;
        pos = next_pos;
    }
}

/// Rotate a vector by `theta` radians in its own vertical plane (about the horizontal axis
/// perpendicular to it): positive raises it. Length is preserved, so a point keeps its range. For an
/// author with no sight to look through (`aim::laying::ScriptedLay`); a gunner's lay is [`lay`]'s.
pub fn lob(v: Vec3, theta: f32) -> Vec3 {
    match Dir3::new(v.cross(Vec3::Y)) {
        Ok(right) => Quat::from_axis_angle(right.into(), theta) * v,
        Err(_) => v, // vertical — no well-defined vertical plane
    }
}

/// The set range. The optic's commit turns the wheel (`sight::drive_gunner_aim`).
pub fn client_plugin(app: &mut App) {
    app.init_match_resource::<Ranging>().add_systems(
        RunFixedMainLoop,
        keep_range_on_scale
            .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop)
            .before(AimCommit)
            .in_set(GameplaySet),
    );
}

/// Taking over another tank brings the set range onto the scale of that tank's sight.
fn keep_range_on_scale(mut ranging: ResMut<Ranging>, views: Query<&TankViews, With<Controlled>>) {
    // No tank before spawn or between possessions.
    if let Some(views) = controlled_one(views.single()) {
        let end = views.gunner.instrument.scale_end_m();
        if ranging.range > end {
            ranging.range = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ballistics::fixture_drag_k;

    /// The aim commit's lookup relies on cached rows preserving every fresh sweep bit for each
    /// speed, drag and scale end, while repeated spawns share the same rows. A key without the end
    /// hands a long scale the rows of a short one.
    #[test]
    fn cached_rows_are_bit_identical_to_fresh_sweep_for_aim_commit() {
        // Fixture data: vary each key field alone.
        for (speed, drag_k, end_m) in [
            (700.0_f32, 0.0001_f32, 1000.0_f32),
            (710.0, 0.0001, 1000.0),
            (700.0, 0.0002, 1000.0),
            (700.0, 0.0001, 2000.0),
        ] {
            let first = RangeTable::for_weapon(speed, drag_k, end_m);
            let cached = RangeTable::for_weapon(speed, drag_k, end_m);
            let fresh = RangeTable::sweep(speed, drag_k, end_m);
            assert!(Arc::ptr_eq(&first.points, &cached.points));
            assert!(fresh.reach() >= end_m);
            assert_eq!(cached.points.len(), fresh.points.len());
            for (cached_row, fresh_row) in cached.points.iter().zip(fresh.points.iter()) {
                assert_eq!(
                    (cached_row.0.to_bits(), cached_row.1.to_bits()),
                    (fresh_row.0.to_bits(), fresh_row.1.to_bits()),
                    "aim commit rows differ for speed={speed}, drag_k={drag_k}, end_m={end_m}"
                );
            }
        }
    }

    /// Fixture (m): a scale's end, past every range asked for below.
    const END_M: f32 = 2500.0;

    /// Fixture rounds on one fixture form, so the coax's lob is its sectional density's alone.
    fn main_gun() -> RangeTable {
        RangeTable::for_weapon(773.0, fixture_drag_k(0.088, 10.2), END_M) // 88 mm, 10.2 kg
    }
    fn coax() -> RangeTable {
        RangeTable::for_weapon(755.0, fixture_drag_k(0.0079, 0.0118), END_M) // 7.9 mm, 11.8 g
    }

    /// The table inverts its own forward simulation: a shell fired at `superelevation(R)` lands at R.
    /// Built from the same flight kernel the live shell uses, so the aim solution can't drift from the
    /// trajectory.
    #[test]
    fn superelevation_round_trips_to_range() {
        let table = main_gun();
        let k = fixture_drag_k(0.088, 10.2);
        for &range in &[400.0_f32, 800.0, 1500.0, 2000.0] {
            let theta = table.superelevation(range);
            let landed = simulate_range(773.0, theta, k, 0.005);
            assert!(
                (landed - range).abs() < range * 0.02 + 5.0,
                "dialed {range} m, shell landed {landed} m"
            );
        }
    }

    /// The aiming signs look for what stands in a round's way along this arc, so it is the shell's
    /// own. Mutants: the straight line; the launch line, without the drop; an arc to the sky.
    #[test]
    fn the_rise_over_the_line_is_the_shells() {
        let (table, k) = (main_gun(), fixture_drag_k(0.088, 10.2));
        let (range, dt) = (1000.0, 0.005);
        let (sin, cos) = table.superelevation(range).sin_cos();
        let mut vel = 773.0 * Vec3::new(cos, sin, 0.0);
        let mut pos = Vec3::ZERO;
        while pos.x < range {
            let rise = table.rise(range, pos.x);
            assert!((rise - pos.y).abs() < 0.05, "{rise} m for a shell at {pos}");
            vel = freeflight_step(vel, k, dt);
            pos += vel * dt;
        }
        assert_eq!(table.rise(2.0 * table.reach(), 500.0), 0.0);
    }

    /// The game's damage model: the dial uses the same flight-nose drag as the fired shell,
    /// including a discarded carrier. The player's range skill relies on the existing range
    /// tolerance at the live march's fixture timestep, not just the table's finer sweep step.
    #[test]
    fn dialed_range_agrees_with_each_flight_nose_and_carrier() {
        let core = r#", penetrator: Some((mass: (1.25, Fixture("fixture")),
            caliber: (0.02, Fixture("fixture"))))"#;
        for (kind, extra) in [("Blunt", ""), ("Capped", ""), ("Discarded", core)] {
            let round = crate::rounds::tests::of_type(kind, "5.0", "0.05", extra);
            let table = RangeTable::for_weapon(round.muzzle_speed, round.drag_k, END_M);
            let fire = crate::ballistics::FireShell::of_round(
                &round,
                Vec3::ZERO,
                Vec3::ZERO,
                Dir3::X,
                crate::spec::FireMechanism::Single,
                false,
                None,
                None,
            );
            for range in [400.0_f32, 800.0, 1500.0, 2000.0] {
                let angle = table.superelevation(range);
                let landed = simulate_range(fire.speed, angle, fire.drag_k, 0.016);
                assert!(
                    (landed - range).abs() < range * 0.02 + 5.0,
                    "{kind}: dialed {range} m, shell landed {landed} m"
                );
            }
        }
    }

    /// The whole reason laying matters later: the light-for-bore coax bleeds speed fast, so it needs
    /// markedly more lob than the 88 at the same range.
    #[test]
    fn coax_out_lobs_the_main_gun() {
        let (main, coax) = (main_gun(), coax());
        for &range in &[400.0_f32, 800.0, 1200.0] {
            assert!(
                coax.superelevation(range) > main.superelevation(range),
                "coax should need more lob than the 88 at {range} m"
            );
        }
    }
}
