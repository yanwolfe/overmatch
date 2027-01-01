//! What the ground takes from a sound on its way over it. Houses and woods take nothing. The design
//! is `.agents/docs/design/sound.md`, "The place around you".

use bevy::prelude::*;
use bevy_seedling::prelude::{SpatialBasicNode, Volume};
use firewheel::dsp::distance_attenuation::MUFFLE_CUTOFF_HZ_MAX;

use super::mix::mix;
use crate::terrain_grid::HeightGrid;

/// Resolution: Hz. The placing node's own filter falls twice as steeply as the law. It meets the
/// law within 0.4 dB at these two notes and within 3 from 63 to 2000 Hz, and takes more above
/// (DERIVED).
const MEETS_AT_HZ: [f32; 2] = [100.0, 1000.0];

/// What the ground takes from a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hill {
    /// Off its low notes, dB.
    takes_db: f32,
    highest_hz: f32,
}

impl Hill {
    /// None in the way.
    const NONE: Self = Self {
        takes_db: 0.0,
        highest_hz: MUFFLE_CUTOFF_HZ_MAX,
    };

    pub(super) fn between(ground: &HeightGrid, from: Vec3, to: Vec3) -> Self {
        detour_m(ground, from, to).map_or(Self::NONE, Self::of)
    }

    /// Maekawa's law of a screen, 10 lg(3 + 20 N) dB, where N is twice the detour over it in
    /// wavelengths, with 1 for his 3. His takes 5 dB at no detour at all, which a screen takes by
    /// degrees from a line that still passes over it; asked only once the line is cut, it would come
    /// and go whole with every bump the line grazes. From a detour of 1 m on the two are within
    /// 0.7 dB (DERIVED). A real screen's shadow ends at 20 to 25 dB; this one's does not.
    fn of(detour_m: f32) -> Self {
        let sound_speed_mps = mix().gun.sound_speed_mps.0.0;
        let [low, high] = MEETS_AT_HZ.map(|hz| 1.0 + 20.0 * 2.0 * detour_m * hz / sound_speed_mps);
        // A filter of one pole divides the power at a note by 1 + (note / cutoff)².
        let highest_hz = MEETS_AT_HZ[1] / (high / low - 1.0).sqrt();
        Self {
            takes_db: 10.0 * low.log10(),
            highest_hz: highest_hz.min(MUFFLE_CUTOFF_HZ_MAX),
        }
    }

    /// A sound as `placed`, from behind this. A voice taken from a sound that has not ended glides
    /// here from the last one's, as it does to its new place.
    pub(super) fn dulls(self, placed: SpatialBasicNode) -> SpatialBasicNode {
        SpatialBasicNode {
            volume: Volume::Decibels(placed.volume.decibels() - self.takes_db),
            muffle_cutoff_hz: placed.muffle_cutoff_hz.min(self.highest_hz),
            ..placed
        }
    }
}

/// How much longer than the straight line the shortest way over the ground is, a string drawn tight
/// between the two; `None` where one sees the other.
fn detour_m(ground: &HeightGrid, from: Vec3, to: Vec3) -> Option<f32> {
    ground.cast_ray(from, to - from, 1.0)?;
    let flat_m = from.xz().distance(to.xz());
    // As finely as the ground is known.
    let steps = (flat_m / ground.world_size() * (ground.size() - 1) as f32).ceil() as u32;
    let over_ground = (1..steps).filter_map(|step| {
        let share = step as f32 / steps as f32;
        let at = from.lerp(to, share);
        (ground.contains_xz(at.x, at.z))
            .then(|| Vec2::new(flat_m * share, ground.height_at(at.x, at.z)))
    });
    let mut string = vec![Vec2::new(0.0, from.y)];
    for next in over_ground.chain([Vec2::new(flat_m, to.y)]) {
        // A corner under the line from the one before it to the next holds the string no longer.
        while let [.., before, corner] = string[..]
            && (corner - before).perp_dot(next - before) >= 0.0
        {
            string.pop();
        }
        string.push(next);
    }
    let length_m: f32 = (string.windows(2)).map(|leg| leg[0].distance(leg[1])).sum();
    // Of a ray that only grazes the ground, rounding may leave a hair less than nothing.
    Some((length_m - from.distance(to)).max(0.0))
}

#[cfg(test)]
pub(super) mod tests {
    use bevy_seedling::prelude::{SamplePlayer, sample_effects};

    use super::super::graph::{Layer, placed};
    use super::super::studio::{Studio, peak};
    use super::*;
    use crate::terrain_grid::TerrainExtent;

    /// Fixture: 64 m of flat ground, 2 m under the studio's ears, known at each metre, but for a
    /// crest one metre to each side at each `(x, height)`.
    pub(in crate::sfx) fn ground(crests: &[(f32, f32)]) -> HeightGrid {
        let size = 65_u8;
        let height = |x: u8| {
            let at = f32::from(x) - 32.0;
            (crests.iter().find(|crest| crest.0 == at)).map_or(-2.0, |crest| crest.1)
        };
        HeightGrid::new(
            (0..size).flat_map(|_| (0..size).map(height)).collect(),
            u32::from(size),
            TerrainExtent {
                world_size_m: 64.0,
                height_offset_m: -2.0,
                height_span_m: 64.0,
            },
        )
    }

    /// The way over the crests is a tight string's: it touches the high ones, passes above a low
    /// one between them, and is as long from either end, at whatever heights the ends are. In sight
    /// there is none. Mutants: a way that follows the ground down, one that knows a single crest,
    /// one that counts a crest under the line, one that looks at the ground more coarsely than it
    /// is known, one measured against the flat distance.
    #[test]
    fn a_sound_goes_the_shortest_way_over() {
        let ways = |crests: &[(f32, f32)], [left, right]: [f32; 2]| {
            let ends = [Vec3::new(-20.0, left, 0.0), Vec3::new(20.0, right, 0.0)];
            [ends, [ends[1], ends[0]]].map(|[from, to]| detour_m(&ground(crests), from, to))
        };
        assert_eq!(ways(&[], [1.0, 1.0]), [None; 2]);
        assert_eq!(ways(&[(-7.0, 10.0)], [12.0, 12.0]), [None; 2]);
        let [near, low, far] = [(-7.0, 10.0), (2.0, 4.0), (11.0, 10.0)];
        for (crests, [left, right], touches) in [
            (&[near][..], [0.0, 0.0], &[near][..]),
            (&[near, low, far], [0.0, 0.0], &[near, far]),
            (&[near], [0.0, 6.0], &[near]),
        ] {
            let (from, to) = (Vec2::new(-20.0, left), Vec2::new(20.0, right));
            let (mut at, mut length_m) = (from, 0.0);
            for corner in touches.iter().map(|&crest| crest.into()).chain([to]) {
                length_m += at.distance(corner);
                at = corner;
            }
            let due = length_m - from.distance(to);
            for detour in ways(crests, [left, right]) {
                let detour = detour.expect("a crest stands between them");
                assert!((detour - due).abs() < 1e-3, "{detour}, not {due}");
            }
        }
    }

    /// What is heard from behind a hill is what the law leaves of it, at a low note and at a high
    /// one: a player tells the hidden gun by its missing highs. One that a line only grazes takes
    /// nothing, so no sound jumps as it goes out of sight. Mutants: a hill that takes as much from
    /// every note, one that takes the low ones, one that takes 5 dB from a detour of nothing.
    #[test]
    fn a_hill_takes_the_high_notes_first() {
        let heard_db = |hill: Hill, hz| {
            let mut studio = Studio::new(100);
            let clip = studio.note(hz, 1.0);
            studio.app.world_mut().spawn((
                Layer::Land,
                // So quiet that nothing on its way rounds it.
                SamplePlayer::new(clip).with_volume(Volume::Decibels(-30.0)),
                Transform::from_xyz(0.0, 0.0, -10.0),
                sample_effects![hill.dulls(placed(50.0, 1.0))],
            ));
            studio.roll(0.3);
            20.0 * peak(&studio.roll(0.2)).log10()
        };
        // Worked out by hand: a detour in metres, and what the law takes at 100 and at 1000 Hz at
        // 340 m/s.
        for (detour_m, takes_db) in [(0.0, [0.0, 0.0]), (0.03, [1.3, 6.6]), (1.0, [11.1, 20.7])] {
            for (hz, due) in [100.0, 1000.0].into_iter().zip(takes_db) {
                let took = heard_db(Hill::NONE, hz) - heard_db(Hill::of(detour_m), hz);
                assert!((took - due).abs() < 0.6, "{took} dB at {hz} Hz, not {due}");
            }
        }
    }
}
