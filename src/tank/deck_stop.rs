//! Where a gun comes to rest on its own tank: how low the barrel can point, at each turn of the
//! turret, before it touches what stands on the hull. Read off the model with the rest of the kind,
//! by one rule for every tank, so a sheet states no such angle.

use std::f32::consts::TAU;
use std::ops::RangeInclusive;
use std::sync::Arc;

use bevy::prelude::*;

/// Resolution: the turns of the turret worked out, two a degree. Three metres out a barrel moves
/// 26 mm between two of them.
const TURNS: usize = 720;
const TURN: f32 = TAU / TURNS as f32;
/// Resolution (m): how far apart the points that stand for a surface lie. A barrel 10 cm thick sinks
/// about 2 mm between two of them.
const STEP_M: f32 = 0.03;

/// The lowest pitch (radians) the gun reaches at each [`TURN`]: its servo's own stop, or higher where
/// the barrel rests on the hull.
#[derive(Clone)]
pub(crate) struct DeckStop(Arc<[f32]>);

/// A part of the hull in the gun's way at the turn `yaw` (radians), too tall to raise the gun over.
#[derive(Debug, PartialEq)]
pub(crate) struct Overtopped<N> {
    pub(crate) part: N,
    pub(crate) yaw: f32,
}

impl DeckStop {
    /// `parts` are the names and the surfaces of the things on the hull, in the yaw servo's rest
    /// frame; `travel` is the pitch servo's own.
    pub(crate) fn new<N>(
        barrel: &Barrel,
        travel: RangeInclusive<f32>,
        parts: impl Iterator<Item = (N, Vec<[Vec3; 3]>)>,
    ) -> Result<Self, Overtopped<N>> {
        let mut lowest = vec![*travel.start(); TURNS];
        for (part, surface) in parts {
            for triangle in surface {
                let top = triangle
                    .map(|corner| corner.y)
                    .into_iter()
                    .fold(f32::MIN, f32::max);
                let farthest =
                    (triangle.map(|corner| corner.xz().length()).into_iter()).fold(0.0, f32::max);
                if top < barrel.clears(farthest, *travel.start()) {
                    continue;
                }
                for_points(triangle, |point| {
                    // Most points of a triangle that reaches into the gun's way do not.
                    if point.y >= barrel.clears(point.xz().length(), *travel.start()) {
                        barrel.for_rests(point, |turn, pitch| {
                            lowest[turn] = lowest[turn].max(pitch);
                        });
                    }
                });
            }
            if let Some(turn) = lowest.iter().position(|rest| rest > travel.end()) {
                return Err(Overtopped {
                    part,
                    yaw: turn as f32 * TURN,
                });
            }
        }
        Ok(Self(lowest.into()))
    }

    /// The lowest pitch with the turret turned to `yaw`, an angle that may count whole turns.
    pub(crate) fn lowest(&self, yaw: f32) -> f32 {
        let turn = yaw.rem_euclid(TAU) / TURN;
        let at = |turn: usize| self.0[turn % TURNS];
        let (before, after) = (at(turn as usize), at(turn as usize + 1));
        before + (after - before) * turn.fract()
    }

    #[cfg(test)]
    pub(crate) fn test(lowest: impl Fn(f32) -> f32) -> Self {
        Self((0..TURNS).map(|turn| lowest(turn as f32 * TURN)).collect())
    }
}

/// A barrel as the hull meets it: round about its bore, which runs along the pitch servo's −Z.
pub(crate) struct Barrel {
    /// The pitch servo in the yaw servo's rest frame, neither turned against the other.
    pivot: Vec3,
    /// The bore, right of and above the pivot.
    bore: Vec2,
    /// The radius (m) in each [`STEP_M`] ahead of the pivot, as far as the muzzle.
    radii: Vec<f32>,
    /// The largest of `radii`.
    thickest: f32,
}

impl Barrel {
    /// The barrel whose surface is `triangles`, in the pitch servo's frame.
    pub(crate) fn new(
        pivot: Vec3,
        bore: Vec2,
        triangles: impl IntoIterator<Item = [Vec3; 3]>,
    ) -> Self {
        let mut radii = Vec::new();
        for triangle in triangles {
            for_points(triangle, |point| {
                // The breech, behind the pivot, stays inside the turret.
                if point.z > 0.0 {
                    return;
                }
                let place = (-point.z / STEP_M) as usize;
                if place >= radii.len() {
                    radii.resize(place + 1, 0.0_f32);
                }
                radii[place] = radii[place].max(point.xy().distance(bore));
            });
        }
        let thickest = radii.iter().copied().fold(0.0, f32::max);
        Self {
            pivot,
            bore,
            radii,
            thickest,
        }
    }

    /// A height the barrel, no lower than the pitch `lowest`, stays above as far as `out` from the
    /// turret's axis, at every turn: a bound that costs less than working out where it rests.
    fn clears(&self, out: f32, lowest: f32) -> f32 {
        let ahead = (out + self.pivot.z).max(0.0);
        let hangs = (self.thickest - self.bore.y).max(0.0) / lowest.cos();
        self.pivot.y + ahead * lowest.min(0.0).tan() - hangs
    }

    /// Visits each turn at which the barrel, lowered far enough, comes to rest on `point` of the yaw
    /// servo's rest frame, with the pitch it rests at.
    fn for_rests(&self, point: Vec3, mut visit: impl FnMut(usize, f32)) {
        let out = point.xz().length();
        let up = point.y - self.pivot.y;
        let bearing = (-point.x).atan2(-point.z);
        // Turned `past` its bearing, the turret has the point `out · sin past` on its right.
        let aside = self.pivot.x + self.bore.x;
        let [from, to] = [aside - self.thickest, aside + self.thickest]
            .map(|right| (bearing + (right / out).clamp(-1.0, 1.0).asin()) / TURN);
        for turn in from.ceil() as i32..=to.floor() as i32 {
            let past = turn as f32 * TURN - bearing;
            let ahead = out * past.cos() + self.pivot.z;
            if ahead <= 0.0 {
                continue;
            }
            let away = ahead.hypot(up);
            let Some(radius) = self.radii.get((away / STEP_M) as usize) else {
                continue; // Past the muzzle.
            };
            let beside = out * past.sin() - aside;
            let under = radius * radius - beside * beside;
            // How far the barrel's underside there hangs below a line from the pivot along the bore.
            let hangs = under.max(0.0).sqrt() - self.bore.y;
            if under > 0.0 && hangs.abs() < away {
                let turn = turn.rem_euclid(TURNS as i32) as usize;
                visit(turn, up.atan2(ahead) + (hangs / away).asin());
            }
        }
    }
}

/// Visits points of the triangle no farther than [`STEP_M`] apart, its corners among them, in rows
/// along its shortest side: a barrel's long slivers would take twenty times as many along another.
fn for_points([a, b, c]: [Vec3; 3], mut visit: impl FnMut(Vec3)) {
    let [apex, from, to] = [[a, b, c], [b, c, a], [c, a, b]]
        .into_iter()
        .min_by(|[_, a, b], [_, c, d]| a.distance(*b).total_cmp(&c.distance(*d)))
        .expect("a triangle has three sides");
    let longest = apex.distance(from).max(apex.distance(to));
    let rows = (longest / STEP_M).ceil().max(1.0);
    for row in 0..=rows as usize {
        let share = row as f32 / rows;
        let (from, to) = (apex.lerp(from, share), apex.lerp(to, share));
        let steps = (from.distance(to) / STEP_M).ceil();
        for step in 0..=steps as usize {
            visit(from.lerp(to, step as f32 / steps.max(1.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture (m, rad): a gun off its turret's axis, its bore off its pivot, whose barrel is thick
    /// near the pivot, thin along its length and thick again at the muzzle.
    const PIVOT: Vec3 = Vec3::new(0.1, 0.5, -0.8);
    const BORE: Vec2 = Vec2::new(-0.05, 0.04);
    const LENGTH: f32 = 3.0;
    const TRAVEL: RangeInclusive<f32> = -0.2..=0.3;

    fn thickness(ahead: f32) -> f32 {
        if (0.5..2.7).contains(&ahead) {
            0.06
        } else {
            0.12
        }
    }

    fn barrel() -> Barrel {
        let ring = |ahead: f32, angle: f32| {
            (BORE + thickness(ahead) * Vec2::from_angle(angle)).extend(-ahead)
        };
        // Slivers along the barrel, one a step, so no triangle spans a change of thickness.
        let slivers = (0..100).flat_map(|step| {
            let ahead = (step as f32 + 0.5) * LENGTH / 100.0;
            (0..64).map(move |side| {
                let angle = side as f32 * TAU / 64.0;
                [
                    ring(ahead, angle),
                    ring(ahead, angle),
                    ring(ahead, angle + TAU / 64.0),
                ]
            })
        });
        Barrel::new(PIVOT, BORE, slivers)
    }

    /// A ridge from `from` to `to`, as a named triangle with no width.
    fn ridge(name: &str, [from, to]: [Vec3; 2]) -> (&str, Vec<[Vec3; 3]>) {
        (name, vec![[from, to, to]])
    }

    /// How deep `point` stands in the barrel laid at `yaw` and `pitch`, worked from the bore's line
    /// alone; negative outside it.
    fn depth(point: Vec3, yaw: f32, pitch: f32) -> f32 {
        let seen = Quat::from_rotation_y(-yaw) * point - PIVOT;
        let seen = Quat::from_rotation_x(-pitch) * seen;
        let ahead = -seen.z;
        if !(0.0..LENGTH).contains(&ahead) {
            return -1.0;
        }
        thickness(ahead) - seen.xy().distance(BORE)
    }

    /// The barrel the player sees never sinks into the deck, and comes down onto it: at every turn it
    /// clears the ridges, and where the hull holds it up, it touches one.
    ///
    /// Mutants: the pivot's or the bore's place left out or on the wrong side, a turn the wrong way
    /// round, one thickness for the whole barrel, a part's points read at its corners only, a bound
    /// that forgets how far the barrel hangs under its bore.
    #[test]
    fn a_lowered_barrel_comes_to_rest_on_what_stands_under_it() {
        /// Slack (m): what two steps of the turret, a step along the surface and a step along the
        /// barrel leave.
        const SLACK: f32 = 0.004;
        // Fixture ridges behind the turret: one across, high and near; one along, low and far; and one
        // that only the thick muzzle touches, under the bore's own lowest line.
        let ridges = [
            [Vec3::new(-0.9, 0.2, 2.2), Vec3::new(0.3, 0.3, 2.2)],
            [Vec3::new(1.2, 0.12, 1.9), Vec3::new(1.4, 0.05, 3.1)],
            [Vec3::new(-3.0, -0.1, 1.9), Vec3::new(-2.9, -0.1, 2.05)],
        ];
        let stop = DeckStop::new(
            &barrel(),
            TRAVEL,
            ridges.map(|at| ridge("ridge", at)).into_iter(),
        )
        .expect("the gun can be raised over each ridge");

        let (mut held, mut free) = (0, 0);
        for turn in 0..TURNS {
            let yaw = turn as f32 * TURN;
            let pitch = stop.lowest(yaw);
            let deepest = ridges
                .into_iter()
                .flat_map(|[from, to]| (0..=400).map(move |i| from.lerp(to, i as f32 / 400.0)))
                .map(|point| depth(point, yaw, pitch))
                .fold(f32::MIN, f32::max);
            assert!(deepest < SLACK, "turned {yaw}, {pitch}: {deepest} m deep");
            if pitch > *TRAVEL.start() {
                held += 1;
                assert!(deepest > -SLACK, "turned {yaw}, {pitch}: {deepest} m clear");
            } else {
                free += 1;
            }
        }
        assert!(held > 60 && free > TURNS / 2, "{held} held, {free} free");
    }

    /// A part the gun cannot be raised over would otherwise be passed through, or hold the gun at its
    /// highest, with nobody told: the sheet hears which part it is, and where. Mutants: such a part
    /// left out in silence; the turn of another part.
    #[test]
    fn a_part_the_gun_cannot_be_raised_over_is_refused() {
        let low = ridge("low", [Vec3::new(-0.9, 0.2, 2.2), Vec3::new(0.3, 0.3, 2.2)]);
        let foot = Vec3::new(2.0, 0.2, 0.0);
        let tall = ridge("tall", [foot, foot + 2.0 * Vec3::Y]);
        let refused = DeckStop::new(&barrel(), TRAVEL, [low, tall].into_iter())
            .err()
            .expect("two metres stand above the gun's highest");
        assert_eq!(refused.part, "tall");
        // On the turret's right, a quarter turn clockwise.
        let off = refused.yaw - 0.75 * TAU;
        assert!(off.abs() < 0.1, "found {off} rad off the part");
    }
}
