//! How the picture of a hit looks (`crate::damage_cam::pen_cam`): `hit` in `assets/ui/tank_viewer.ron`, whose text says
//! what each entry is. The game's damage model, game state only.

use bevy::prelude::*;
use serde::Deserialize;

use crate::checked::{Amount, Finite, Fraction, Lane, Positive, Positives, Share, Span, Tint};
use crate::damage_cam::ShotVerdict;
use crate::provenance::Sourced;
use crate::tank_surface::Srgb;
use crate::tank_viewer::Block;

/// `srgb` as light.
pub(crate) fn light(srgb: Srgb) -> Vec3 {
    super::colour(srgb, 1.0).to_linear().to_vec3()
}

/// Looks that a shader reads as they are, in the order of its own `struct Shade`.
macro_rules! shade {
    ($(#[$doc:meta])* $name:ident: $($lane:ident)+) => {
        $(#[$doc])*
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        pub(crate) struct $name {
            $($lane: Sourced<Lane>,)+
        }

        impl $name {
            pub(crate) const LANES: usize = [$(stringify!($lane)),+].len();

            pub(crate) fn lanes(&self) -> [Vec4; Self::LANES] {
                [$(self.$lane.0.0),+]
            }

            #[cfg(test)]
            fn names() -> [&'static str; Self::LANES] {
                [$(stringify!($lane)),+]
            }
        }
    };
}

shade! {
    /// Of `assets/shaders/pen_cam_body.wesl`.
    BodyShade: lit gloss lamp glass behind inner quiet held held_light heat channel rim rim_from pop seam painted hollow
}

shade! {
    /// Of `assets/shaders/pen_cam_light.wesl`.
    StrokeShade: halo halo_from hole crew scar scored burst rough ball spikes fire fire_core glow glows room
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HitLook {
    pub(crate) frame: FrameLook,
    pub(crate) clock: HitClock,
    pub(crate) eyes: HitEyes,
    pub(crate) tank: TankLook,
    pub(crate) parts: PartsLook,
    pub(crate) way: WayLook,
    pub(crate) debris: DebrisLook,
    pub(crate) marks: MarksLook,
    pub(crate) burst: BurstLook,
    pub(crate) ground: (Sourced<Tint>, Sourced<Tint>),
    pub(crate) bodies: BodyShade,
    pub(crate) strokes: StrokeShade,
}

/// The corner on the screen, in UI pixels.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrameLook {
    pub(crate) in_px: Sourced<Positive>,
    /// Its width over its height.
    pub(crate) aspect: Sourced<Positive>,
    /// Of the window's.
    pub(crate) width: Sourced<Share>,
    pub(crate) width_px: Sourced<Span>,
    pub(crate) edge_px: Sourced<Positive>,
    pub(crate) sign_px: Sourced<Positive>,
    pub(crate) sign_in_px: Sourced<Positives>,
    pub(crate) opens_from: Sourced<Share>,
    /// The height of the corner and of a picture over the whole window, in the px of every other look of a hit.
    pub(crate) height_in_px: Sourced<Positives>,
}

/// Something of each verdict.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OfVerdict<T> {
    penetration: T,
    stopped: T,
    bounced: T,
    damaged: T,
}

impl<T> OfVerdict<T> {
    pub(crate) fn of(&self, verdict: ShotVerdict) -> &T {
        match verdict {
            ShotVerdict::Penetration => &self.penetration,
            ShotVerdict::NonPen => &self.stopped,
            ShotVerdict::Ricochet => &self.bounced,
            ShotVerdict::Damaged => &self.damaged,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HitClock {
    pub(crate) after_s: Sourced<Positive>,
    pub(crate) open_s: Sourced<Positive>,
    pub(crate) close_s: Sourced<Positive>,
    pub(crate) own_s: Sourced<Positive>,
    pub(crate) crossfade_s: Sourced<Positive>,
    /// From open to the contact: of a cut, and of all else.
    pub(crate) lead_s: (Sourced<Positive>, Sourced<Positive>),
    pub(crate) slowed: Sourced<Positive>,
    pub(crate) longest_s: Sourced<Positive>,
    pub(crate) fill_s: Sourced<Positive>,
    pub(crate) apart_s: Sourced<Positive>,
    pub(crate) bounce_s: Sourced<Positive>,
    pub(crate) stands_s: Sourced<Positive>,
    pub(crate) least_s: OfVerdict<Sourced<Positive>>,
    /// When the eye sets out, and how long it is on its way: of a cut, and of all else.
    pub(crate) push_s: (Sourced<Positives>, Sourced<Positives>),
    pub(crate) verdict_s: Sourced<Positive>,
    pub(crate) drift_deg_per_s: Sourced<Positive>,
    pub(crate) orbit_deg_per_s: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HitEyes {
    pub(crate) edge: Sourced<Share>,
    pub(crate) field_deg: Sourced<Positive>,
    pub(crate) cut: CutEye,
    pub(crate) bounce: BounceEye,
    pub(crate) angle: AngleEye,
    pub(crate) parts: PartsEye,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CutEye {
    pub(crate) field_deg: Sourced<Positive>,
    pub(crate) aside_deg: Sourced<Finite>,
    pub(crate) up: Sourced<Finite>,
    pub(crate) width_m: Sourced<Span>,
    pub(crate) steel_wide: Sourced<Positive>,
    pub(crate) path_wide: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BounceEye {
    pub(crate) face: Sourced<Amount>,
    pub(crate) face_enough: Sourced<Fraction>,
    pub(crate) from_left: Sourced<Amount>,
    pub(crate) off_rise: Sourced<Amount>,
    pub(crate) rise_deg: Sourced<Finite>,
    pub(crate) rises_deg: Sourced<Vec<Finite>>,
    pub(crate) leg_m: Sourced<Positive>,
    pub(crate) leg_calibres: Sourced<Positive>,
    pub(crate) over: Sourced<Share>,
    pub(crate) under: Sourced<Share>,
    pub(crate) nearest: Sourced<Fraction>,
}

/// Onto the angle of a bounce.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AngleEye {
    pub(crate) aside_deg: Sourced<Finite>,
    /// How far off it stands, of what the whole tank needs.
    pub(crate) nearest: Sourced<Share>,
    /// How far into the tank from the point touched it looks, of the picture's height.
    pub(crate) inward: Sourced<Share>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PartsEye {
    pub(crate) across: Sourced<Amount>,
    pub(crate) first: Sourced<Amount>,
    pub(crate) others: Sourced<Amount>,
    pub(crate) from_left: Sourced<Amount>,
    pub(crate) off_rise: Sourced<Amount>,
    pub(crate) rise_deg: Sourced<Finite>,
    pub(crate) asides_deg: Sourced<Vec<Finite>>,
    pub(crate) side_from: Sourced<Fraction>,
    pub(crate) side_enough: Sourced<Fraction>,
    pub(crate) round_hit_m: Sourced<Positive>,
    pub(crate) before_hit_m: Sourced<Positive>,
    pub(crate) least_push: Sourced<Fraction>,
    pub(crate) hides: Sourced<Fraction>,
    pub(crate) onto_hit: Sourced<Share>,
    pub(crate) glass: SideEye,
    pub(crate) outside: SideEye,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SideEye {
    pub(crate) face: Sourced<Amount>,
    pub(crate) face_enough: Sourced<Fraction>,
    pub(crate) seen: Sourced<Amount>,
    pub(crate) rises_deg: Sourced<Vec<Finite>>,
    pub(crate) nearest: Sourced<Fraction>,
}

/// Colours of a module, a crew member and a shell.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OfPart<T> {
    pub(crate) module: T,
    pub(crate) crew: T,
    pub(crate) shell: T,
}

impl<T> OfPart<Sourced<T>> {
    /// That of a `block` with an HP pool.
    pub(crate) fn of(&self, block: Block) -> &T {
        match block {
            Block::Module => &self.module.0,
            Block::Crew => &self.crew.0,
            Block::Shell => &self.shell.0,
            Block::Armour | Block::Gear => panic!("{block:?} has no HP pool"),
        }
    }
}

/// Glass: how much of what is behind it it hides, seen square on and more at its edges.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GlassLook {
    pub(crate) square_on: Sourced<Share>,
    pub(crate) edges: Sourced<Share>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TankLook {
    /// What wears no paint, by its row in `materials.ron`.
    pub(crate) bare: (String, Sourced<Srgb>),
    pub(crate) dims: Sourced<Share>,
    pub(crate) quiet: OfPart<Sourced<Srgb>>,
    pub(crate) faces: FacesLook,
    pub(crate) channel_calibres: Sourced<Positive>,
    pub(crate) channel_cools_per_s: Sourced<Positive>,
    pub(crate) held_s: Sourced<Positives>,
    pub(crate) least_held_px: Sourced<Positive>,
    pub(crate) cut_from_m: Sourced<Positive>,
    pub(crate) faces_from_m: Sourced<Positive>,
    pub(crate) thin: Sourced<Share>,
    pub(crate) hull: GlassLook,
    pub(crate) hull_near: Sourced<Share>,
    pub(crate) struck: GlassLook,
    pub(crate) struck_lit: Sourced<Share>,
    pub(crate) struck_flash: Sourced<Share>,
    pub(crate) flash_fades_per_s: Sourced<Positive>,
    pub(crate) struck_tone: Sourced<Share>,
    pub(crate) still: GlassLook,
    pub(crate) clear: GlassLook,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FacesLook {
    pub(crate) plain: Sourced<Srgb>,
    pub(crate) bare: Sourced<Srgb>,
    pub(crate) passed: Sourced<Srgb>,
    pub(crate) struck: Sourced<Srgb>,
    pub(crate) others_dim: Sourced<Share>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PartsLook {
    pub(crate) whole: OfPart<Sourced<Srgb>>,
    pub(crate) reduced: OfPart<Sourced<Srgb>>,
    pub(crate) out: OfPart<Sourced<Srgb>>,
    pub(crate) rim: Sourced<Share>,
    pub(crate) out_rim: OfPart<Sourced<Share>>,
    pub(crate) pop: Sourced<Share>,
    pub(crate) out_pop: Sourced<Share>,
    pub(crate) pop_fades_per_s: Sourced<Positive>,
    pub(crate) pointed_pop: Sourced<Share>,
    pub(crate) seam_px: Sourced<Positive>,
}

/// A line that widens and brightens from one end to the other.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StrokeLook {
    pub(crate) px: Sourced<Positives>,
    pub(crate) share: Sourced<(Share, Share)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WayLook {
    pub(crate) before_m: Sourced<Positive>,
    pub(crate) before_near_m: Sourced<Positive>,
    pub(crate) after_bounce_m: Sourced<Positive>,
    pub(crate) stands_past_m: Sourced<Positive>,
    pub(crate) colour: Sourced<Tint>,
    pub(crate) inside: Sourced<Tint>,
    pub(crate) round: StrokeLook,
    pub(crate) small_round: StrokeLook,
    pub(crate) small_below_mm: Sourced<Positive>,
    pub(crate) cut: StrokeLook,
    pub(crate) under: Sourced<Tint>,
    pub(crate) under_px: Sourced<Positive>,
    pub(crate) under_share: Sourced<Share>,
    pub(crate) least_round_px: Sourced<Positive>,
    pub(crate) pointed_times: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DebrisLook {
    pub(crate) spent_m: Sourced<Positive>,
    pub(crate) trace: Sourced<Tint>,
    pub(crate) trace_px: Sourced<Positives>,
    pub(crate) trace_from: Sourced<Share>,
    /// Of what reached a part that is pointed at, and of the rest.
    pub(crate) pointed_times: Sourced<Positives>,
    pub(crate) onto_out: Sourced<Share>,
    pub(crate) onto_reduced: Sourced<Share>,
    pub(crate) of_burst: Sourced<Share>,
    pub(crate) idle: Sourced<Share>,
    pub(crate) head: Sourced<Tint>,
    pub(crate) head_px: Sourced<Positives>,
    pub(crate) head_share: Sourced<Share>,
    pub(crate) head_reach: Sourced<Share>,
    pub(crate) head_fades_s: Sourced<Positive>,
    pub(crate) end: Sourced<Tint>,
    pub(crate) end_m: Sourced<Positive>,
    pub(crate) end_px: Sourced<Positives>,
    pub(crate) end_share: Sourced<(Share, Share)>,
    pub(crate) end_fades_per_s: Sourced<Positive>,
    pub(crate) onto_plate: OntoPlateLook,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OntoPlateLook {
    pub(crate) light: Sourced<Tint>,
    pub(crate) flash: Sourced<Positive>,
    pub(crate) px: Sourced<Positives>,
    pub(crate) share: Sourced<(Share, Share)>,
    pub(crate) reach_px: Sourced<Positive>,
    pub(crate) least: Sourced<Share>,
    pub(crate) start: Sourced<Share>,
    pub(crate) drawn_s: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MarksLook {
    pub(crate) calibres: Sourced<Positive>,
    pub(crate) least_px: Sourced<Positive>,
    pub(crate) rim: Sourced<Tint>,
    pub(crate) hot: Sourced<Tint>,
    pub(crate) crew: Sourced<Tint>,
    pub(crate) scar: Sourced<Tint>,
    pub(crate) scar_calibres: Sourced<Positives>,
    pub(crate) scar_radius_calibres: Sourced<Positive>,
    pub(crate) scar_px: Sourced<Positive>,
    pub(crate) scar_s: Sourced<Positive>,
    pub(crate) keeps: Sourced<Share>,
    pub(crate) cools_per_s: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BurstLook {
    pub(crate) size_m: Sourced<Positive>,
    pub(crate) lasts_s: Sourced<Positive>,
    pub(crate) glows: Sourced<(Share, Share)>,
    pub(crate) glow_fades_per_s: Sourced<Positive>,
    /// The age of the flash and the glow in a picture that stands still.
    pub(crate) still: Sourced<(Share, Share)>,
    pub(crate) lamp: Sourced<Tint>,
    pub(crate) lamp_reach_m: Sourced<Positive>,
    pub(crate) lamp_flash: Sourced<Share>,
    pub(crate) lamp_glow: Sourced<Share>,
    pub(crate) lamp_glow_outside: Sourced<Share>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A shader reads each look under the name data gives it. The player would see one look worn by another thing, and
    /// nothing would refuse it. Mutant: two lanes that changed places.
    #[test]
    fn the_shaders_read_the_looks_in_the_order_they_are_written() {
        let read = |shader: &str| -> Vec<String> {
            let text = crate::assets::asset_root().join("shaders").join(shader);
            let text = std::fs::read_to_string(text).unwrap();
            let (_, shade) = text.split_once("struct Shade {").expect("it has its looks");
            let (shade, _) = shade.split_once('}').unwrap();
            (shade.lines())
                .filter_map(|line| line.trim().strip_suffix(": vec4<f32>,"))
                .map(str::to_owned)
                .collect()
        };
        assert_eq!(read("pen_cam_body.wesl"), BodyShade::names());
        assert_eq!(read("pen_cam_light.wesl"), StrokeShade::names());
    }
}
