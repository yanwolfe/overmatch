//! Required presentation data for the game's damage-model view; game state only.
//! Admission rejects absent fields, nonfinite values and test-only provenance before play.

use crate::provenance::{Sourced, from_shipped_str};
use bevy::math::{Vec3, Vec4};
use serde::{Deserialize, de::Error as _};
use std::sync::OnceLock;

const FILE: &str = "assets/vfx/presentation.ron";
const DATA: &str = include_str!("../../assets/vfx/presentation.ron");

pub(super) trait Finite {
    fn finite(&self) -> bool;
}
impl Finite for f32 {
    fn finite(&self) -> bool {
        self.is_finite()
    }
}
impl Finite for u32 {
    fn finite(&self) -> bool {
        true
    }
}
impl<T: Finite> Finite for (T, T) {
    fn finite(&self) -> bool {
        self.0.finite() && self.1.finite()
    }
}
impl Finite for Vec3 {
    fn finite(&self) -> bool {
        self.is_finite()
    }
}
impl Finite for Vec4 {
    fn finite(&self) -> bool {
        self.is_finite()
    }
}

pub(super) fn finite<T: Finite>(value: &T) -> Result<(), &'static str> {
    if value.finite() {
        Ok(())
    } else {
        Err("finite")
    }
}
pub(super) fn nonnegative(value: &f32) -> Result<(), &'static str> {
    finite(value)?;
    if *value >= 0.0 {
        Ok(())
    } else {
        Err("nonnegative")
    }
}
pub(crate) fn positive_vec3(value: &Vec3) -> Result<(), &'static str> {
    positive(&value.x)?;
    positive(&value.y)?;
    positive(&value.z)
}
fn dominant_fraction(value: &f32) -> Result<(), &'static str> {
    finite(value)?;
    if *value > 0.5 && *value <= 1.0 {
        Ok(())
    } else {
        Err("in (0.5,1] so opposite unit directions cannot cancel")
    }
}
pub(crate) fn positive(value: &f32) -> Result<(), &'static str> {
    finite(value)?;
    if *value > 0.0 {
        Ok(())
    } else {
        Err("positive")
    }
}
pub(crate) fn fraction(value: &f32) -> Result<(), &'static str> {
    finite(value)?;
    if (0.0..=1.0).contains(value) {
        Ok(())
    } else {
        Err("in [0,1]")
    }
}
pub(super) fn positive_fraction(value: &f32) -> Result<(), &'static str> {
    positive(value)?;
    fraction(value)
}
pub(crate) fn fraction_vec3(value: &Vec3) -> Result<(), &'static str> {
    value.to_array().iter().try_for_each(fraction)
}
pub(super) fn positive_pair(value: &(f32, f32)) -> Result<(), &'static str> {
    positive(&value.0)?;
    positive(&value.1)
}
pub(crate) fn sampled_pair(value: &(f32, f32)) -> Result<(), &'static str> {
    positive_pair(value)?;
    if value.0 <= value.1 {
        Ok(())
    } else {
        Err("ordered from low to high")
    }
}
fn count(value: &u32) -> Result<(), &'static str> {
    if *value > 0 {
        Ok(())
    } else {
        Err("a positive count")
    }
}
pub(crate) fn count_pair(value: &(u32, u32)) -> Result<(), &'static str> {
    if value.0 > 0 && value.0 <= value.1 {
        Ok(())
    } else {
        Err("a positive ordered count range")
    }
}

// The macro keeps each field's type, required provenance and admission check together.
macro_rules! look_table {
    ($vis:vis $name:ident { $($field:ident: $ty:ty => $check:ident,)* }) => {
        #[derive(Debug)]
        $vis struct $name { $($vis $field: $ty,)* }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                #[derive(Deserialize)]
                #[serde(deny_unknown_fields)]
                struct Fields { $($field: Sourced<$ty>,)* }
                let fields = Fields::deserialize(deserializer)?;
                $(if let Err(expected) = $check(&fields.$field.0) {
                    return Err(D::Error::custom(format!("{}.{} must be {expected}; author a valid presentation value", stringify!($name), stringify!($field))));
                })*
                Ok(Self { $($field: fields.$field.0,)* })
            }
        }
    };
}
pub(crate) use look_table;

look_table! { pub(super) ImpactLook {
    debris_gravity: Vec3 => finite,
    dust_lifetime: (f32, f32) => sampled_pair,
    dust_size: (f32, f32) => positive_pair,
    dust_normal_push: f32 => finite,
    dust_rise: f32 => finite,
    dust_alpha: f32 => fraction,
    dust_frame_rate: f32 => nonnegative,
    dust_spin_max: f32 => nonnegative,
    ping_lifetime: f32 => positive,
    ping_size: f32 => positive,
    ping_glow: f32 => finite,
    spark_count: (u32, u32) => count_pair,
    spark_speed: (f32, f32) => sampled_pair,
    spark_lifetime: (f32, f32) => sampled_pair,
    spark_stretch: (f32, f32) => sampled_pair,
    spark_width_ratio: f32 => positive,
    spark_glow: f32 => finite,
    spark_spread: (f32, f32) => finite,
    ground_mark_size: f32 => positive,
    ground_mark_lifetime: f32 => positive,
    scar_fade: Vec4 => finite,
    scar_end_scale: f32 => finite,
    scar_shade: f32 => positive,
    armor_flash_size: f32 => positive,
    armor_flash_lifetime: f32 => positive,
    armor_flash_glow: f32 => finite,
    armor_spark_count: (u32, u32) => count_pair,
    armor_spark_speed: (f32, f32) => sampled_pair,
    armor_spark_lifetime: (f32, f32) => sampled_pair,
    armor_spark_stretch: (f32, f32) => sampled_pair,
    armor_spark_width_ratio: f32 => positive,
    armor_spark_glow: f32 => finite,
    armor_spark_spread: (f32, f32) => finite,
    armor_spark_deflect_bias: f32 => dominant_fraction,
    spall_puff_size: (f32, f32) => positive_pair,
    spall_puff_lifetime: (f32, f32) => sampled_pair,
    spall_puff_alpha: f32 => fraction,
    spall_puff_rise: f32 => finite,
    flame_lick_size: (f32, f32) => positive_pair,
    flame_lick_lifetime: f32 => positive,
    flame_lick_glow: f32 => finite,
    flame_lick_rise: f32 => finite,
    dust_sharpness: f32 => positive,
    spark_sharpness: f32 => positive,
    impact_reference_energy_j: f32 => positive,
    impact_size_exponent: f32 => positive,
    flash_sharpness: f32 => positive,
    powder_luma: (f32, f32) => finite,
    spark_green: (f32, f32) => finite,
    spark_blue: (f32, f32) => finite,
    spark_heat: (f32, f32) => finite,
    hot_green: (f32, f32) => finite,
    hot_blue: (f32, f32) => finite,
    hot_heat: (f32, f32) => finite,
    surface_clearance_m: f32 => positive,
    wide_quad_clearance_m: f32 => positive,
    ping_end_scale: f32 => finite,
    spark_end_scale: f32 => finite,
    flash_end_scale: f32 => finite,
    spall_push_mps: f32 => finite,
    flame_push_mps: f32 => finite,
    spall_sharpness: f32 => positive,
    soft_particle_depth: f32 => finite,
    powder_erosion_end: f32 => fraction,
    scar_erosion_end: f32 => fraction,
    streak_erosion_end: f32 => fraction,
    flame_erosion_end: f32 => fraction,
    soil_shade: Vec4 => finite,
}}
pub(super) fn impact() -> &'static ImpactLook {
    &load().impact
}

look_table! { pub(super) TrailLook {
    luma: (f32, f32) => finite,
    red: f32 => finite,
    green: (f32, f32) => finite,
    blue: (f32, f32) => finite,
    warmth: f32 => finite,
    heat: (f32, f32) => finite,
    shape: Vec4 => finite,
    glow: (f32, f32) => finite,
    lateral_variation: (f32, f32) => finite,
    noise_blend: f32 => fraction,
    noise_cells: (u32, u32) => count_pair,
}}
pub(super) fn trail() -> &'static TrailLook {
    &load().trail
}

look_table! { pub(crate) DiagramLook {
    run_out_m: f32 => nonnegative,
    reach_calibres: f32 => positive,
}}
pub(crate) fn diagram() -> &'static DiagramLook {
    &load().diagram
}

look_table! { pub(crate) ConstructionCracks {
    half_width_m: f32 => positive,
    standoff_m: f32 => positive,
    color_srgb: Vec3 => fraction_vec3,
}}
pub(crate) fn construction_cracks() -> &'static ConstructionCracks {
    &load().construction_cracks
}

look_table! { pub(crate) ConstructionTwigs {
    sky_lean: f32 => nonnegative,
    roughness: f32 => fraction,
}}
pub(crate) fn construction_twigs() -> &'static ConstructionTwigs {
    &load().construction_twigs
}

look_table! { pub(crate) ConstructionWood {
    split_light: f32 => fraction,
    wood_roughness: f32 => fraction,
    fibre_m: f32 => positive,
    fibre_run_m: f32 => positive,
    fibre_shade: f32 => nonnegative,
    fibre_relief: f32 => nonnegative,
    finer_run: f32 => positive,
    finer_wide: f32 => positive,
    finer_counts: f32 => nonnegative,
    stave_size: f32 => positive,
    stave_relief: f32 => nonnegative,
    groove_shade: f32 => nonnegative,
    darkest: f32 => fraction,
}}
pub(crate) fn construction_wood() -> &'static ConstructionWood {
    &load().construction_wood
}

look_table! { pub(crate) ConstructionPressed {
    thin_m: f32 => positive,
    whole_to_m: f32 => positive,
    reach_m: f32 => positive,
    flattened: f32 => fraction,
    lies_m: f32 => finite,
    uneven_m: f32 => nonnegative,
    aside_m: f32 => nonnegative,
    crumple_m: f32 => positive,
    snap_m: f32 => positive,
    gap_m: f32 => nonnegative,
    rods_gone: f32 => fraction,
    limbs_gone: f32 => fraction,
    twigs_gone: f32 => fraction,
    twig_snap_m: f32 => positive,
    mud: f32 => fraction,
    mud_uneven: f32 => fraction,
    mud_patch_m: f32 => positive,
    mud_linear: Vec3 => fraction_vec3,
}}
pub(crate) fn construction_pressed() -> &'static ConstructionPressed {
    &load().construction_pressed
}

look_table! { pub(crate) ConstructionCoat {
    patch_m: f32 => positive,
    ragged_m: f32 => positive,
    ragged: f32 => nonnegative,
    corner_m: f32 => positive,
    corner: f32 => nonnegative,
    foot_m: f32 => positive,
    foot: f32 => nonnegative,
    soiled: f32 => positive,
    run_m: f32 => positive,
    run_long_m: f32 => positive,
    runs: f32 => nonnegative,
    rim: f32 => positive,
    rim_shade: f32 => fraction,
    damp_m: f32 => positive,
    damp_apart: f32 => fraction,
    damp_roughness: f32 => fraction,
    age: f32 => nonnegative,
    bared: f32 => nonnegative,
    plinth_m: f32 => positive,
    plinth_apart: f32 => fraction,
    plinth_waver_m: f32 => nonnegative,
    splash_m: f32 => positive,
    drop_m: f32 => positive,
    drops: f32 => nonnegative,
    clumps: f32 => nonnegative,
    struck: f32 => positive,
    soil_linear: Vec3 => fraction_vec3,
    damp_linear: Vec3 => fraction_vec3,
    splash_linear: Vec3 => fraction_vec3,
}}
pub(crate) fn construction_coat() -> &'static ConstructionCoat {
    &load().construction_coat
}

look_table! { pub(crate) ConstructionHoles {
    broken_share: f32 => fraction,
    broken_m: f32 => positive,
    chipped_m: f32 => nonnegative,
    bedded_share: f32 => fraction,
    bed_steep: f32 => fraction,
    unit_apart: f32 => fraction,
    chips: f32 => fraction,
    chip_m: f32 => positive,
    splinter_wide_m: f32 => positive,
    splinter_deep_m: f32 => positive,
    splinter_long: f32 => positive,
    splinter_longer_m: f32 => nonnegative,
    stripped: f32 => fraction,
    splinter_strays: f32 => fraction,
    splinter_strays_m: f32 => nonnegative,
}}
pub(crate) fn construction_holes() -> &'static ConstructionHoles {
    &load().construction_holes
}

look_table! { pub(crate) ConstructionMends {
    every_m: (f32, f32) => positive_pair,
    share: f32 => fraction,
    least: f32 => positive_fraction,
    ragged_m: f32 => nonnegative,
}}
pub(crate) fn construction_mends() -> &'static ConstructionMends {
    &load().construction_mends
}

look_table! { pub(crate) ConstructionJoinery {
    frame_wide_m: f32 => positive,
    frame_deep_m: f32 => positive,
    frame_proud_m: f32 => nonnegative,
    sill_high_m: f32 => positive,
    sill_out_m: f32 => positive,
    sill_past_m: f32 => positive,
    post_m: f32 => positive,
    bar_m: f32 => positive,
    rows: u32 => count,
    panes_gone: f32 => fraction,
    pane_lean_deg: f32 => nonnegative,
    glass_srgb: Vec3 => fraction_vec3,
    glass_hides: f32 => fraction,
    glass_roughness: f32 => fraction,
    jamb_wide_m: f32 => positive,
    jamb_deep_m: f32 => positive,
    leaf_m: f32 => positive,
    ajar: f32 => fraction,
    ajar_deg: (f32, f32) => sampled_pair,
    shutter_m: f32 => positive,
    shut: f32 => fraction,
    open_deg: (f32, f32) => sampled_pair,
    boards: u32 => count,
    board_wide_m: f32 => positive,
    board_m: f32 => positive,
    board_past_m: f32 => nonnegative,
    board_askew_deg: f32 => nonnegative,
}}
pub(crate) fn construction_joinery() -> &'static ConstructionJoinery {
    &load().construction_joinery
}

look_table! { pub(crate) WiresLook {
    thick_m: f32 => positive,
    srgb: Vec3 => fraction_vec3,
    taut_m: (f32, f32) => sampled_pair,
    torn_m: (f32, f32) => sampled_pair,
    torn_deg: (f32, f32) => sampled_pair,
}}
pub(crate) fn wires() -> &'static WiresLook {
    &load().wires
}

look_table! { pub(super) RubbleDustLook {
    cloud_per_matter: f32 => positive,
    radius_m: (f32, f32) => sampled_pair,
    birth_scale: f32 => fraction,
    lifetime_s: (f32, f32) => sampled_pair,
    alpha: f32 => fraction,
    rise_mps: f32 => nonnegative,
}}
pub(super) fn rubble_dust() -> &'static RubbleDustLook {
    &load().rubble_dust
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VfxLook {
    impact: ImpactLook,
    trail: TrailLook,
    diagram: DiagramLook,
    construction_cracks: ConstructionCracks,
    construction_twigs: ConstructionTwigs,
    construction_wood: ConstructionWood,
    construction_pressed: ConstructionPressed,
    construction_coat: ConstructionCoat,
    construction_holes: ConstructionHoles,
    construction_mends: ConstructionMends,
    construction_joinery: ConstructionJoinery,
    wires: WiresLook,
    rubble_dust: RubbleDustLook,
}

pub(super) fn load() -> &'static VfxLook {
    static LOOK: OnceLock<VfxLook> = OnceLock::new();
    LOOK.get_or_init(|| parse(DATA).unwrap_or_else(|error| panic!("{error}")))
}

fn parse(text: &str) -> Result<VfxLook, String> {
    let look: VfxLook = from_shipped_str(FILE, text)?;
    let pressed = &look.construction_pressed;
    if pressed.whole_to_m >= pressed.reach_m {
        return Err(format!(
            "{FILE}: construction_pressed.reach_m must be over whole_to_m: between them pressing fades out"
        ));
    }
    Ok(look)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Keep provenance valid so a value edit reaches its field's domain gate, independently of
    // the shipped number's spelling. The presentation table declares one field per line.
    fn with_value(field: &str, value: &str) -> String {
        let prefix = format!("{field}:");
        DATA.lines()
            .map(|line| {
                if line.trim_start().starts_with(&prefix) {
                    format!("{field}: ({value}, Taste(\"admission fixture\")),")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Effect consumers require complete authored values in their declared domains before play.
    #[test]
    fn presentation_is_required_and_checked_before_play() {
        parse(DATA).unwrap();
        for field in [
            "run_out_m",
            "reach_calibres",
            "half_width_m",
            "standoff_m",
            "color_srgb",
            "sky_lean",
            "roughness",
            "split_light",
            "wood_roughness",
            "fibre_m",
            "fibre_run_m",
            "fibre_shade",
            "fibre_relief",
            "dust_size",
        ] {
            let missing = DATA
                .lines()
                .filter(|line| !line.trim_start().starts_with(&format!("{field}:")))
                .collect::<Vec<_>>()
                .join("\n");
            let error = parse(&missing).unwrap_err();
            assert!(error.contains(FILE) && error.contains(field), "{error}");
        }
        for (field, value) in [
            ("armor_spark_deflect_bias", "0.5"),
            ("dust_alpha", "NaN"),
            ("half_width_m", "0.0"),
            ("standoff_m", "0.0"),
            ("sky_lean", "-0.1"),
            ("roughness", "1.1"),
            ("fibre_m", "0.0"),
            ("fibre_run_m", "0.0"),
            ("split_light", "1.1"),
            ("fibre_shade", "-0.1"),
            ("fibre_relief", "-0.1"),
            ("reach_m", "0.1"),
        ] {
            let error = parse(&with_value(field, value)).unwrap_err();
            assert!(error.contains(FILE) && error.contains(field), "{error}");
        }
        let error = parse(&DATA.replace("Taste(", "Fixture(")).unwrap_err();
        assert!(
            error.contains(FILE) && error.contains("Fixture provenance is test-only"),
            "{error}"
        );
        let cracks = &parse(DATA).unwrap().construction_cracks;
        let rgb = cracks.color_srgb.to_array();
        for invalid in [f32::NAN, -0.1, 1.1] {
            for channel in 0..3 {
                let mut color = rgb;
                color[channel] = invalid;
                let value = format!("({}, {}, {})", color[0], color[1], color[2]);
                let error = parse(&with_value("color_srgb", &value)).unwrap_err();
                assert!(
                    error.contains(FILE) && error.contains("color_srgb"),
                    "{error}"
                );
            }
        }
    }
}
