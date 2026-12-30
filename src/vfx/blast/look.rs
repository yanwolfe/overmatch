//! `assets/vfx/blast.ron`: what every blast looks like, checked before play.

use std::sync::LazyLock;

use bevy::math::Vec3;
use serde::{Deserialize, de::Error as _};

use crate::provenance::{Sourced, from_shipped_str};
use crate::vfx::look::{
    finite, fraction, fraction_vec3, look_table, nonnegative, positive, positive_fraction,
    positive_pair, positive_vec3, sampled_pair,
};

use super::film::Pour;

look_table! { pub(super) ScaleLook {
    reference_j: f32 => positive,
    size: f32 => positive,
}}

look_table! { pub(super) BurstLook {
    smoke_linear: Vec3 => fraction_vec3,
    smoke_share: f32 => positive_fraction,
    lumps_shade: f32 => fraction,
    fire_cd_m2: f32 => positive,
    wears: f32 => fraction,
    wind_mps: Vec3 => finite,
    drifts_after_s: f32 => nonnegative,
    even: f32 => fraction,
}}

look_table! { pub(super) EarthLook {
    own_share: f32 => positive,
    stands_s: f32 => positive,
    thins_from: f32 => fraction,
}}

look_table! { pub(super) WallLook {
    stands_s: f32 => positive,
    thins_from: f32 => fraction,
    leans_rad: f32 => nonnegative,
}}

look_table! { pub(super) ClodLook {
    fingers: u32 => finite,
    in_finger: (f32, f32) => sampled_pair,
    rises_rad: (f32, f32) => positive_pair,
    rises_between_rad: (f32, f32) => sampled_pair,
    speed_mps: (f32, f32) => sampled_pair,
    slower: (f32, f32) => sampled_pair,
    spread_rad: (f32, f32) => positive_pair,
    holds_m3: f32 => positive,
    smallest: f32 => positive_fraction,
    rarer: f32 => positive,
    drag_per_s: (f32, f32) => positive_pair,
    foot_m: f32 => positive,
    shade: (f32, f32) => sampled_pair,
}}

impl ClodLook {
    /// A clod's radius as a share of the largest one's, by `chance` of 0..1.
    pub(super) fn sized(&self, chance: f32) -> f32 {
        self.smallest + (1.0 - self.smallest) * chance.powf(self.rarer)
    }

    /// The radius of the largest, m: with so many of these sizes all of them together are `holds_m3`.
    pub(super) fn largest_m(&self) -> f32 {
        let count = self.fingers as f32 * 0.5 * (self.in_finger.0 + self.in_finger.1);
        // The mean of the cube of `sized`.
        let (least, more, p) = (self.smallest, 1.0 - self.smallest, self.rarer);
        let mean = least.powi(3)
            + 3.0 * least.powi(2) * more / (p + 1.0)
            + 3.0 * least * more.powi(2) / (2.0 * p + 1.0)
            + more.powi(3) / (3.0 * p + 1.0);
        (self.holds_m3 / (count * mean * 4.0 / 3.0 * std::f32::consts::PI)).cbrt()
    }
}

look_table! { pub(super) JetLook {
    count: u32 => finite,
    rises_rad: (f32, f32) => positive_pair,
    rises_between_rad: (f32, f32) => sampled_pair,
    reach_m: (f32, f32) => sampled_pair,
    rarer: f32 => positive,
    stops_per_s: (f32, f32) => sampled_pair,
    foot_m: f32 => positive,
    tip_m: f32 => positive,
    wider: (f32, f32) => sampled_pair,
    widens_mps: (f32, f32) => positive_pair,
    hides_m: f32 => positive,
    fades_s: (f32, f32) => sampled_pair,
    shade: (f32, f32) => sampled_pair,
}}

look_table! { pub(super) BitLook {
    shutter_s: f32 => positive,
    keeps: f32 => fraction,
    ragged: f32 => fraction,
    soft: (f32, f32) => positive_pair,
    tumbles_rad_per_s: (f32, f32) => sampled_pair,
}}

look_table! { pub(super) FlashLook {
    peak_cd: Vec3 => positive_vec3,
    fades_s: f32 => positive,
    embers_cd: Vec3 => positive_vec3,
    embers_fade_s: f32 => positive,
    ends_s: f32 => positive,
    height_m: f32 => nonnegative,
    radius_m: f32 => positive,
    range_m: f32 => positive,
    glow_m: f32 => positive,
    glow_cd_m2: Vec3 => positive_vec3,
    glow_s: f32 => positive,
    splinters: u32 => finite,
    splinter_mps: (f32, f32) => sampled_pair,
    splinter_drag_per_s: (f32, f32) => sampled_pair,
    splinter_s: (f32, f32) => sampled_pair,
    splinter_m: (f32, f32) => sampled_pair,
    splinter_cd_m2: Vec3 => positive_vec3,
    splinter_keeps: f32 => fraction,
}}

// A ball: how high its middle stands, a share of the cloud's height; its radius, a share of half the
// cloud's width; the most it takes of the sun.
look_table! { pub(super) ShadeLook {
    low: Vec3 => fraction_vec3,
    high: Vec3 => fraction_vec3,
    thins_from: f32 => fraction,
    comes_s: (f32, f32) => sampled_pair,
}}

look_table! { pub(super) CloudLook {
    light_power: f32 => positive,
    thin_more: f32 => nonnegative,
    lump_m: (f32, f32) => positive_pair,
    lump_depth: (f32, f32) => positive_pair,
    worn_depth: f32 => nonnegative,
    lump_shade: (f32, f32) => positive_pair,
    soil_shows: (f32, f32) => sampled_pair,
    fire_cover: f32 => positive,
    fire_lumps: (f32, f32) => positive_pair,
    fire_shade: (f32, f32) => positive_pair,
    cool: Vec3 => fraction_vec3,
    warm: Vec3 => fraction_vec3,
    hot: Vec3 => fraction_vec3,
    warm_at: (f32, f32) => sampled_pair,
    hot_at: (f32, f32) => sampled_pair,
    fine_repeats: (f32, f32) => positive_pair,
    fine_rim: f32 => fraction,
    fine_core: f32 => fraction,
    fine_shade: f32 => fraction,
    fine_relief: f32 => fraction,
    fine_fire: f32 => fraction,
}}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BlastLook {
    pub(super) scale: ScaleLook,
    pub(super) burst: BurstLook,
    pub(super) earth: EarthLook,
    pub(super) wall: WallLook,
    pub(super) clods: ClodLook,
    pub(super) chips: ClodLook,
    pub(super) jets: JetLook,
    pub(super) bits: BitLook,
    pub(super) flash: FlashLook,
    pub(super) shade: ShadeLook,
    pub(super) cloud: CloudLook,
}

impl BlastLook {
    /// How long a cloud of size 1 from this film stands, s, and the share of that after which it thins.
    pub(super) fn stands(&self, pour: Pour) -> (f32, f32) {
        match pour {
            Pour::Earth => (self.earth.stands_s, self.earth.thins_from),
            Pour::Wall => (self.wall.stands_s, self.wall.thins_from),
        }
    }
}

/// Read at start ([`super::plugin`]), so a wrong value stops the game before play.
pub(super) fn look() -> &'static BlastLook {
    static LOOK: LazyLock<BlastLook> = LazyLock::new(|| {
        from_shipped_str(
            "assets/vfx/blast.ron",
            include_str!("../../../assets/vfx/blast.ron"),
        )
        .unwrap_or_else(|error| panic!("{error}"))
    });
    &LOOK
}
