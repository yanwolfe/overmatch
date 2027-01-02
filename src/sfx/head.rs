//! How a head hears a sound from any side: each ear has it filtered by the head and its own shell,
//! and the far one later. `assets/sfx/head.bin` is one measured head (`scripts/sfx/head_table.py`
//! makes it); why this, and not the library's own, is `.agents/docs/design/sound.md`, "Two ears".
//!
//! Each way to an ear is the straight one. A copy of a sound that comes off the ground or a wall,
//! each through the head from its own side, was rejected: it swung a steady tone by 28 dB in one
//! turn of the camera (MEASURED on the owner's page), where the straight way alone leaves it level.

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_4, TAU};
use std::sync::LazyLock;

use bevy::prelude::*;

use super::hearing::along;
use super::mix::mix;
use super::output::EARS;
use super::synth::goes;

/// The samples a filter is long.
const TAPS: usize = 96;
/// The table's directions: every 5 degrees round from straight ahead to the left, at each height
/// from 60 degrees under the ears to straight over them, 15 apart.
const ROUND: usize = 72;
const HEIGHTS: usize = 11;
const LOWEST_DEG: f32 = -60.0;
const HEIGHT_DEG: f32 = 15.0;
const WAYS: usize = HEIGHTS * ROUND;

const MADE: &[u8; WAYS * (size_of::<f32>() + TAPS * size_of::<i16>())] =
    include_bytes!("../../assets/sfx/head.bin");
/// What a sample of 1 is in it.
const ONE: f32 = 8_192.0;

/// Resolution: the samples kept of what an ear has had: the most that the table delays one by,
/// 34.3, and what reads between two samples.
const LATE: usize = 40;
/// Resolution: every sound is so much later, for the curve between two samples to have those after
/// it.
const AHEAD: f32 = 2.0;
/// Resolution: how fast a sound goes round to where it is told, s. A picture's step taken at once
/// is a step in the sound.
const TURNS_S: f32 = 0.012;
/// Resolution: how far a sound turns before its filters are made anew, as a cosine: a quarter of a
/// degree, under the one that the sharpest ears tell apart ([`super::hearing`]).
const TURNED: f32 = 0.999_990_5;

/// What one ear has of a sound from one direction.
#[derive(Clone, Copy)]
struct Way {
    filter: [f32; TAPS],
    /// Samples.
    late: f32,
}

/// Those of the left ear. The right one is its mirror.
static LEFT: LazyLock<Vec<Way>> = LazyLock::new(|| {
    let (late, filters) = MADE.split_at(WAYS * size_of::<f32>());
    let filters = filters.as_chunks::<{ TAPS * size_of::<i16>() }>().0;
    (late.as_chunks().0.iter().zip(filters))
        .map(|(late, filter)| {
            let taps = filter.as_chunks().0;
            Way {
                filter: std::array::from_fn(|tap| f32::from(i16::from_le_bytes(taps[tap])) / ONE),
                late: f32::from_le_bytes(*late),
            }
        })
        .collect()
});

impl Way {
    /// The left ear's from `toward`, in the head's frame, between the four next to it in the table.
    fn of_left(toward: Vec3) -> Self {
        let round = (-toward.x).atan2(-toward.z).rem_euclid(TAU) / TAU * ROUND as f32;
        let height = (toward.y.clamp(-1.0, 1.0).asin().to_degrees() - LOWEST_DEG) / HEIGHT_DEG;
        let height = height.clamp(0.0, (HEIGHTS - 1) as f32);
        let (under, side) = ((height as usize).min(HEIGHTS - 2), round as usize);
        let (up, on) = (height - under as f32, round - side as f32);
        let mut way = Self {
            filter: [0.0; TAPS],
            late: 0.0,
        };
        for (row, of_row) in [(under, 1.0 - up), (under + 1, up)] {
            for (column, of_column) in [(side, 1.0 - on), (side + 1, on)] {
                let (near, share) = (&LEFT[row * ROUND + column % ROUND], of_row * of_column);
                way.late += share * near.late;
                for (tap, near) in way.filter.iter_mut().zip(&near.filter) {
                    *tap += share * near;
                }
            }
        }
        way
    }

    fn of_both(toward: Vec3) -> [Self; EARS] {
        [toward, toward * Vec3::new(-1.0, 1.0, 1.0)].map(Self::of_left)
    }
}

/// Adds to `out` what `filter` makes of `sound`, which begins [`TAPS`] samples before it. Eight
/// taps at a time: one costs as much again in what it loads and stores.
fn filtered(sound: &[f32], filter: &[f32; TAPS], out: &mut [f32]) {
    for (eighth, taps) in filter.as_chunks::<8>().0.iter().enumerate() {
        let from: [&[f32]; 8] =
            std::array::from_fn(|tap| &sound[TAPS - 8 * eighth - tap..][..out.len()]);
        for (n, out) in out.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (tap, from) in taps.iter().zip(from) {
                sum += tap * from[n];
            }
            *out += sum;
        }
    }
}

/// What each of four samples has in a place `past` the second, on the curve through them (Catmull
/// and Rom): straight lines dull what moves.
fn between(past: f32) -> [f32; 4] {
    let square = past * past;
    [
        0.5 * (square * (2.0 - past) - past),
        0.5 * (square * (3.0 * past - 5.0) + 2.0),
        0.5 * (square * (4.0 - 3.0 * past) + past),
        0.5 * square * (past - 1.0),
    ]
}

/// Adds to `out` what an ear has had, whose first [`LATE`] samples came before it, as late as goes
/// from the one to the other of `late`.
fn delayed(had: &[f32], [from, to]: [f32; 2], out: &mut [f32]) {
    // The sample before the place that is so late, and how far past it that is.
    let place = |late: f32| {
        let whole = (AHEAD + late).ceil();
        (LATE - whole as usize, whole - AHEAD - late)
    };
    if from == to {
        let (at, past) = place(from);
        let shares = between(past);
        for (out, near) in out.iter_mut().zip(had[at - 1..].windows(4)) {
            *out += (shares.iter().zip(near))
                .map(|(share, near)| share * near)
                .sum::<f32>();
        }
        return;
    }
    let grows = (to - from) / out.len() as f32;
    for (n, out) in out.iter_mut().enumerate() {
        let (at, past) = place(from + grows * n as f32);
        let near = &had[n + at - 1..][..4];
        *out += (between(past).iter().zip(near))
            .map(|(share, near)| share * near)
            .sum::<f32>();
    }
}

/// How much of a sound that comes from `toward` each of two speakers gives. Both ears hear both of
/// them past the player's own head, so they tell the side by the level alone.
fn leans(toward: Vec3) -> [f32; EARS] {
    let side = toward.xz().normalize_or_zero().x * mix().panning.0.0;
    let turn = (1.0 + side) * FRAC_PI_4;
    [turn.cos(), turn.sin()]
}

/// Room to work in, for blocks of up to so many samples.
pub(super) struct Bench {
    sound: Vec<f32>,
    had: Vec<f32>,
    turned: Vec<f32>,
}

impl Bench {
    pub(super) fn new(most_frames: usize) -> Self {
        // Read before the first sound needs it.
        LazyLock::force(&LEFT);
        Self {
            sound: vec![0.0; TAPS + most_frames],
            had: vec![0.0; LATE + most_frames],
            turned: vec![0.0; most_frames],
        }
    }
}

/// One sound as the head has it, from block to block.
pub(super) struct Heard {
    /// Where it is, and where it was when its ways were made.
    toward: Vec3,
    made_for: Vec3,
    /// Through the speakers and past the head. None before the first block.
    speakers: Option<bool>,
    ways: [Way; EARS],
    sound: [f32; TAPS],
    had: [[f32; LATE]; EARS],
}

impl Heard {
    pub(super) fn new(toward: Vec3) -> Self {
        Self {
            toward,
            made_for: toward,
            speakers: None,
            ways: Way::of_both(toward),
            sound: [0.0; TAPS],
            had: [[0.0; LATE]; EARS],
        }
    }

    /// Adds `sound` to what the `ears` have, as it goes round to `toward`, a direction in their
    /// frame; for the `speakers` or through the head. Either way as loud as the sound itself over
    /// all directions.
    pub(super) fn hear(
        &mut self,
        sound: &[f32],
        toward: Vec3,
        speakers: bool,
        bench: &mut Bench,
        ears: &mut [&mut [f32]; EARS],
    ) {
        let frames = sound.len();
        let goes = goes(frames, TURNS_S);
        let was = self.toward;
        self.toward = (self.toward.lerp(toward, goes)).normalize_or(toward);
        // A player who changes it hears the one go over into the other within the block.
        let shares = [
            self.speakers.replace(speakers).unwrap_or(speakers),
            speakers,
        ]
        .map(f32::from);
        if shares != [0.0; 2] {
            for ((ear, from), to) in ears.iter_mut().zip(leans(was)).zip(leans(self.toward)) {
                let levels = along(sound.iter().copied(), [from * shares[0], to * shares[1]]);
                (ear.iter_mut().zip(levels))
                    .for_each(|(out, (sample, level))| *out += sample * level);
            }
            if shares == [1.0; 2] && self.rests() {
                return;
            }
        }
        let turned = (self.toward.dot(self.made_for) < TURNED).then(|| {
            self.made_for = self.toward;
            Way::of_both(self.toward)
        });
        let whole = &mut bench.sound[..TAPS + frames];
        whole[..TAPS].copy_from_slice(&self.sound);
        let shares = shares.map(|speakers| (1.0 - speakers) * FRAC_1_SQRT_2);
        for (whole, (sample, share)) in whole[TAPS..]
            .iter_mut()
            .zip(along(sound.iter().copied(), shares))
        {
            *whole = sample * share;
        }
        self.sound.copy_from_slice(&whole[frames..]);
        for (ear, out) in ears.iter_mut().enumerate() {
            let had = &mut bench.had[..LATE + frames];
            had[..LATE].copy_from_slice(&self.had[ear]);
            had[LATE..].fill(0.0);
            filtered(whole, &self.ways[ear].filter, &mut had[LATE..]);
            let mut late = [self.ways[ear].late; 2];
            if let Some(turned) = &turned {
                let next = &mut bench.turned[..frames];
                next.fill(0.0);
                filtered(whole, &turned[ear].filter, next);
                for (n, (had, next)) in had[LATE..].iter_mut().zip(next).enumerate() {
                    *had += (*next - *had) * n as f32 / frames as f32;
                }
                late[1] = turned[ear].late;
                self.ways[ear] = turned[ear];
            }
            self.had[ear].copy_from_slice(&had[frames..]);
            delayed(had, late, out);
        }
    }

    pub(super) fn toward(&self) -> Vec3 {
        self.toward
    }

    /// Nothing of what went through the head is left to hear.
    pub(super) fn rests(&self) -> bool {
        let silent = |samples: &[f32]| samples.iter().all(|x| x.abs() < super::hearing::SILENT);
        silent(&self.sound) && self.had.iter().all(|had| silent(had))
    }
}

#[cfg(test)]
mod tests {
    use super::super::output::BLOCK;
    use super::super::synth::rate;
    use super::*;

    /// What both ears have of `sound`, which goes round as `toward` has it, block by block.
    fn heard(sound: &[f32], toward: impl Fn(usize) -> Vec3) -> [Vec<f32>; EARS] {
        heard_by(sound, |block| (toward(block), false))
    }

    /// The same, block by block through the speakers or not.
    fn heard_by(sound: &[f32], told: impl Fn(usize) -> (Vec3, bool)) -> [Vec<f32>; EARS] {
        let mut bench = Bench::new(BLOCK);
        let mut heard = Heard::new(told(0).0);
        let mut ears = [(); EARS].map(|()| vec![0.0; sound.len()]);
        let [left, right] = &mut ears;
        let outs = left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK));
        for (n, (sound, (left, right))) in sound.chunks(BLOCK).zip(outs).enumerate() {
            let (toward, speakers) = told(n);
            heard.hear(sound, toward, speakers, &mut bench, &mut [left, right]);
        }
        ears
    }

    fn tone(hz: f32, seconds: f32) -> Vec<f32> {
        (0..(seconds * rate()) as usize)
            .map(|n| (n as f32 * hz * TAU / rate()).sin())
            .collect()
    }

    fn loud(sound: &[f32]) -> f32 {
        (sound.iter().map(|x| x * x).sum::<f32>() / sound.len() as f32).sqrt()
    }

    /// The level between 1 and 9 kHz, where a head is in the way: of tones a third of an octave
    /// apart.
    fn level_db(toward: Vec3) -> [f32; EARS] {
        let tones = (0..10).map(|third| 1_000.0 * 2.0_f32.powf(third as f32 / 3.0));
        let sums = tones.fold([0.0; EARS], |sums: [f32; EARS], hz| {
            let ears = heard(&tone(hz, 0.1), |_| toward);
            std::array::from_fn(|ear| sums[ear] + loud(&ears[ear][BLOCK..]).powi(2))
        });
        sums.map(|sum| 10.0 * (sum / 5.0).log10())
    }

    /// In the level of the ears, to the left by so many degrees.
    fn aside(deg: f32) -> Vec3 {
        Quat::from_rotation_y(deg.to_radians()) * Vec3::NEG_Z
    }

    /// PLAYERS TELL WHERE A SOUND IS BY BOTH EARS: a sound at the side is louder in the ear on that
    /// side, and there first; one ahead is alike in both, and clearer than one behind. The owner's
    /// page had the same head. Mutants: the two ears swapped, or the table read the other way
    /// round; ahead and behind swapped; an ear without its delay.
    #[test]
    fn a_head_tells_the_sides_apart() {
        let click: Vec<f32> = (0..2 * BLOCK).map(|n| f32::from(n == 0)).collect();
        // Where the middle of a click's power under 1.5 kHz is, samples.
        let comes = |ear: &[f32]| {
            let (mut low, mut power, mut at) = (0.0, 0.0, 0.0);
            for (n, x) in ear.iter().enumerate() {
                low += super::super::synth::passes(1_500.0) * (x - low);
                power += low * low;
                at += low * low * n as f32;
            }
            at / power
        };
        for deg in [40.0, 90.0, 140.0] {
            for (near, far, deg) in [(0, 1, deg), (1, 0, -deg)] {
                let db = level_db(aside(deg));
                assert!(db[near] > db[far] + 6.0, "{deg}: {db:?}");
                let ears = heard(&click, |_| aside(deg));
                let later_us = (comes(&ears[far]) - comes(&ears[near])) / rate() * 1e6;
                // Expectation: a head is 15 to 20 cm wide, and sound goes round it in under a
                // millisecond.
                assert!((200.0..1_000.0).contains(&later_us), "{deg}: {later_us}");
            }
        }
        let [ahead, behind] = [0.0, 180.0].map(|deg| level_db(aside(deg)));
        assert!((ahead[0] - ahead[1]).abs() < 0.1, "{ahead:?}");
        assert!((behind[0] - behind[1]).abs() < 0.1, "{behind:?}");
        assert!(ahead[0] > behind[0] + 1.0, "{ahead:?}, {behind:?}");
    }

    /// A TURN OF THE HEAD IS HEARD AS ONE SOUND GOING ROUND, AT ANY SPEED OF THE MOUSE: no step at
    /// the edge of a block, where the filters and the delays change. Mutants: filters that change
    /// at once, a delay that jumps, a direction that is not followed but taken.
    #[test]
    fn a_hard_turn_does_not_click() {
        const HZ: f32 = 400.0;
        let sound = tone(HZ, 1.0);
        // What is in it over 3 kHz, which a tone alone has none of.
        let rough = |deg_a_block: f32| {
            let ears = heard(&sound, |block| aside(block as f32 * deg_a_block));
            (ears.iter())
                .flat_map(|ear| ear[BLOCK..].windows(3))
                .map(|near| (near[2] - 2.0 * near[1] + near[0]).abs())
                .fold(0.0, f32::max)
        };
        // Fixture: 720 degrees a second, a flick of the mouse.
        let (still, flick) = (rough(0.0), rough(720.0 * BLOCK as f32 / rate()));
        // A tone's own bend, in the ear that has it the loudest.
        let bend = (HZ * TAU / rate()).powi(2);
        assert!(still < 1.5 * bend && flick < 2.5 * bend, "{still}, {flick}");
    }

    /// WHO HEARS THE GAME THROUGH SPEAKERS HAS THE SIDE OF A SOUND BY ITS LEVEL, AND THE SOUND AS
    /// IT WAS MADE: nobody's head is put before their own, and the setting changes without a step.
    /// Mutants: the head kept for the speakers, left and right swapped, a switch that cuts.
    #[test]
    fn speakers_have_a_sound_by_its_level() {
        let sound = tone(400.0, 0.5);
        for (deg, louder) in [(90.0, 0), (-90.0, 1)] {
            let ears = heard_by(&sound, |_| (aside(deg), true));
            let levels = leans(aside(deg));
            assert!(levels[louder] > levels[1 - louder]);
            for (ear, level) in ears.iter().zip(levels) {
                let off = (ear.iter().zip(&sound)).map(|(ear, sound)| (ear - sound * level).abs());
                assert!(off.fold(0.0, f32::max) < 1e-5, "{deg}");
            }
        }
        let ears = heard_by(&sound, |block| (aside(30.0), (block / 8) % 2 == 1));
        // A tone's own bend; the head is late by up to 0.8 ms, a third of its wave.
        let bend = (400.0 * TAU / rate()).powi(2);
        for ear in &ears {
            let bends = ear[BLOCK..].windows(3);
            let rough = bends.map(|near| (near[2] - 2.0 * near[1] + near[0]).abs());
            let rough = rough.fold(0.0, f32::max);
            assert!(rough < 2.0 * bend, "{rough}, and the tone bends by {bend}");
        }
    }

    /// Nothing of a sound is lost by it, nor made: from all round it is as loud in the two ears
    /// together as it is. A mutant that forgets that there are two.
    #[test]
    fn a_head_takes_nothing_from_a_sound() {
        let sound = tone(700.0, 0.1);
        let round = (0..36).map(|n| {
            let ears = heard(&sound, |_| aside(n as f32 * 10.0));
            ears.iter()
                .map(|ear| loud(&ear[BLOCK..]).powi(2))
                .sum::<f32>()
        });
        let db = 10.0 * (round.sum::<f32>() / 36.0 / loud(&sound).powi(2)).log10();
        assert!(db.abs() < 1.5, "{db}");
    }

    /// The table is read as it was made, and an ear keeps as much as any way is late. Mutants: a
    /// row or a column too few, a filter's taps taken for delays.
    #[test]
    fn the_table_is_a_heads() {
        assert!(
            LEFT.iter()
                .all(|way| (0.0..LATE as f32 - AHEAD - 2.0).contains(&way.late))
        );
        // A table's own direction is its own way.
        let way = Way::of_left(aside(90.0));
        let own = &LEFT[4 * ROUND + 18];
        assert!((way.late - own.late).abs() < 1e-2);
        let off = way
            .filter
            .iter()
            .zip(&own.filter)
            .map(|(a, b)| (a - b).abs());
        assert!(off.fold(0.0, f32::max) < 1e-3);
    }

    /// A sound that has ended is soon over. A mutant that never rests, and costs its time for the
    /// rest of the match.
    #[test]
    fn a_sound_that_ends_rests() {
        let (mut bench, mut heard) = (Bench::new(BLOCK), Heard::new(Vec3::X));
        let mut hear = |sound: &[f32]| {
            let [mut left, mut right] = [[0.0; BLOCK]; EARS];
            heard.hear(
                sound,
                Vec3::X,
                false,
                &mut bench,
                &mut [&mut left, &mut right],
            );
            heard.rests()
        };
        assert!(!hear(&tone(400.0, 0.1)[..BLOCK]));
        hear(&[0.0; BLOCK]);
        assert!(hear(&[0.0; BLOCK]));
    }
}
