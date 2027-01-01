//! How far debris counts, for the picture of a hit: a direction of a field (a spall cone or a burst's) is drawn to
//! where a crew station turning its mean face to it would still show a lost HP point
//! (`.agents/docs/design/armor-penetration-and-damage.md` §5). The game's damage model, game state only.
//!
//! A field's strength is in HP points, its record's joules times its own mechanism's unit; its emission in HP points
//! per steradian of the field's support; its intensity, `emission / r²`, in HP points per m². The crew face is the
//! struck tank's own ([`Kind::crew_face`](crate::kind::Kind::crew_face)).

use std::f32::consts::TAU;

use crate::ballistics::least_shown_hp;
use crate::ballistics::spall_cone::FieldDescriptor;

/// How far (m) from its origin a direction of `field` of `strength` HP points still shows a lost one at a crew station of
/// mean face `crew_face` (m²).
pub(super) fn shown_to(strength: f32, field: FieldDescriptor, crew_face: f32) -> f32 {
    (emission(strength, field) * crew_face / least_shown_hp() as f32).sqrt()
}

/// The emission (HP points per steradian) of a direction of `field` of `strength` HP points: each of its `N` directions
/// stands for an `N`th of its support and deposits an `N`th of its strength.
pub(crate) fn emission(strength: f32, field: FieldDescriptor) -> f32 {
    strength / (solid_angle(field.half_angle()) - solid_angle(field.inner_angle()))
}

/// The solid angle `2π (1 − cos α) = 4π sin²(α/2)` (sr) of a cone of half-angle `half_angle` (rad), in the
/// second form: the first cancels, and in f32 it is zero below about 2.4·10⁻⁴ rad (DERIVED: `α²/2` under half
/// an ulp of 1, `2⁻²⁵`), while the field law admits cones down to about 10⁻⁸ rad.
fn solid_angle(half_angle: f32) -> f32 {
    let half = (0.5 * half_angle).sin();
    2.0 * TAU * half * half
}

/// The intensity (HP points per m²) at `r` metres along a direction of `emission`.
#[cfg(test)]
pub(crate) fn intensity(emission: f32, r: f32) -> f32 {
    emission / (r * r)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drawn direction ends where the HP it costs a crew station stops showing: the player takes the length of a ray for how far
    /// the debris counted. Fixture: a cap and a ring over two faces. Mutants: the whole sphere for a field's support,
    /// half a point for the least one shown, a length that goes with the intensity and not its root.
    #[test]
    fn debris_is_drawn_to_where_it_would_still_show_a_lost_point() {
        for field in [
            FieldDescriptor::ball(0.45),
            FieldDescriptor::ring(0.45, 10.0_f32.to_radians()),
        ] {
            for face in [0.1, 0.4] {
                let end = shown_to(12.0, field, face);
                let dose = intensity(emission(12.0, field), end) * face;
                let least = least_shown_hp() as f32;
                assert!(
                    (dose / least - 1.0).abs() < 1e-5,
                    "{field:?}, {face}: {dose}"
                );
            }
        }
    }
}
