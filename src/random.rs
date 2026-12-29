//! SplitMix64 streams of random numbers: for what the server alone draws and sends as state, and
//! for scripts that repeat from their seed.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

/// A stream of draws, the same from the same seed.
pub(crate) struct Draws(u64);

impl Draws {
    pub(crate) fn seeded(seed: u64) -> Self {
        Self(seed)
    }

    /// Another stream on every run, from the system's random numbers, for `what`.
    pub(crate) fn unforeseen(what: &str) -> Self {
        Self(RandomState::new().hash_one(what))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Uniform in `[low, high)`.
    pub(crate) fn within(&mut self, (low, high): (f32, f32)) -> f32 {
        low + (high - low) * (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A number below `count`, each as likely: rejection removes the incomplete modulo bucket.
    pub(crate) fn below(&mut self, count: usize) -> usize {
        let bound = count as u64;
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let drawn = self.next();
            if drawn >= threshold {
                return (drawn % bound) as usize;
            }
        }
    }
}
