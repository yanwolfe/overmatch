//! Running-gear phase from belt travel and the sheet's contact and sprocket datums.
//!
//! Road wheels roll at their declared tread radius; wrapped idlers follow their pin circle.
//! Sprockets turn one tooth per material link, and lay the place the sheet declares
//! ([`crate::spec::SprocketSpec::first_shoe_rad`]) on the middle of the list's first shoe. No view
//! mesh can change those datums.

use bevy::math::Affine3A;
use bevy::prelude::*;

// ---------------------------------------------------------------------------------------------
// The phase law
// ---------------------------------------------------------------------------------------------

/// Belt travel → axle angle for a wheel the belt ROLLS on, wrapped per revolution in `f64` before
/// the `f32` cast so a long session's accumulated travel never erodes the angle's precision.
///
/// The sign is the one place the rotation convention lives, and it is forced: positive phase scrolls
/// the belly toward `+z` whichever end drives, so a wheel's contact point must travel `+z`, and a
/// positive rotation about `+x` moves the bottom of a wheel toward `−z`. Hence negative. The load
/// gate certifies the finite positive radius.
pub(crate) fn spin_angle(travel: f64, radius: f32) -> f32 {
    assert!(
        radius.is_finite() && radius > 0.0,
        "the load gate certifies a finite positive rolling radius"
    );
    let circumference = f64::from(radius) * std::f64::consts::TAU;
    -(travel.rem_euclid(circumference) / f64::from(radius)) as f32
}

/// Where the middle of a first shoe lies on the sprocket at belt travel `travel`: the side-plane
/// angle (rad) that link 0 carries round from the loop's arc-length origin.
///
/// `origin` is the angle zero travel puts pin 0 at, and a link's middle lies half a tooth past its
/// pin. The travel wraps per full REVOLUTION of the sprocket in `f64`, before the `f32` cast. The
/// angle increases, because positive travel carries the belt counter-clockwise around the loop, and
/// so around every wheel inside it, in the `(z, y)` side plane the angle is measured in.
///
/// Each revolution lays another link here, always one that wears the list's first shoe: the sheet's
/// shoe count divides both the links and the teeth (`TankSpec::validate`). Every whole tooth from
/// here is the middle of some link, so a sprocket whose teeth stand between pins has its tips there.
pub(crate) fn first_shoe_angle(travel: f64, pitch: f32, teeth: u32, origin: f32) -> f32 {
    let tooth = std::f32::consts::TAU / teeth as f32;
    let per_revolution = f64::from(pitch) * f64::from(teeth);
    let turn = (travel.rem_euclid(per_revolution) / per_revolution * std::f64::consts::TAU) as f32;
    origin + tooth / 2.0 + turn
}

/// Belt travel → sprocket node spin about the hull's lateral axis (rad): **put the sprocket's
/// declared place under the first shoe**.
///
/// `first_shoe` is where that place stands at zero spin (the tank sheet); the target is
/// [`first_shoe_angle`]. A positive spin about the hull's `+x` DECREASES a side-plane angle, so the
/// difference is taken place-minus-target — the same flip [`spin_angle`] carries.
pub(crate) fn sprocket_angle(
    travel: f64,
    pitch: f32,
    teeth: u32,
    origin: f32,
    first_shoe: f32,
) -> f32 {
    assert!(
        pitch.is_finite() && pitch > 0.0 && teeth >= 3,
        "the load gate certifies positive pitch and a sprocket pin polygon"
    );
    first_shoe - first_shoe_angle(travel, pitch, teeth, origin)
}

/// Reduce an angle to the signed representative nearest zero within one `period` — "how far off is
/// it, and which way", for readouts and for assertions about a periodic quantity.
#[cfg(test)]
pub(crate) fn fold(angle: f32, period: f32) -> f32 {
    (angle + period / 2.0).rem_euclid(period) - period / 2.0
}

// ---------------------------------------------------------------------------------------------
// Posing a bound node
// ---------------------------------------------------------------------------------------------

/// The node's local transform with its origin `moved` (m) and turned by `angle` about `axle`, both in
/// its parent's space.
///
/// Two things are load-bearing. The spin PRE-multiplies the authored rotation — that applies it in
/// the node's PARENT space, so it is a rotation about the hull's lateral axis whatever the node's
/// own baked orientation is; post-multiplying would spin about the node's own `x`, which a baked
/// 180° Y flip silently reverses (one track's wheels turning backwards). And the translation is
/// untouched by the spin, which is what makes this a rotation about the NODE ORIGIN — the
/// hand-corrected true axle (bake invariant `rotating_nodes_carry_their_own_axle_origin`) — rather
/// than about the model origin. The authored scale is carried, never assumed.
pub(crate) fn gear_transform(rest: &Transform, moved: Vec3, axle: Vec3, angle: f32) -> Transform {
    Transform {
        translation: rest.translation + moved,
        rotation: Quat::from_axis_angle(axle, angle) * rest.rotation,
        scale: rest.scale,
    }
}

/// A checked parent-space pose for a rigid running-gear node. Parent scale must be uniform:
/// otherwise a hull-axis rotation needs shear, which a local `Transform` cannot represent.
#[derive(Clone, Copy)]
pub(crate) struct GearFrame {
    rest: Transform,
    /// The hull's `+z`, `+y` and `+x` in the parent's space.
    aft: Vec3,
    up: Vec3,
    axle: Vec3,
}

#[derive(Debug)]
pub(crate) struct GearFrameFault;

impl std::fmt::Display for GearFrameFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("running-gear parent axes must be finite, orthogonal and uniformly scaled; bake parent scale/shear into the mesh before export")
    }
}

impl GearFrame {
    pub(crate) fn new(rest: Transform, hull_from_parent: Affine3A) -> Result<Self, GearFrameFault> {
        let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| hull_from_parent.transform_vector3(axis));
        let scale2 = axes[0].length_squared();
        // ASSUMED f32 representation tolerance for composed uniform parent frames.
        let tolerance = 128.0 * f32::EPSILON * scale2;
        if !scale2.is_finite()
            || scale2 <= 0.0
            || axes
                .iter()
                .any(|axis| !axis.is_finite() || (axis.length_squared() - scale2).abs() > tolerance)
            || axes[0].dot(axes[1]).abs() > tolerance
            || axes[0].dot(axes[2]).abs() > tolerance
            || axes[1].dot(axes[2]).abs() > tolerance
        {
            return Err(GearFrameFault);
        }
        let parent_from_hull = hull_from_parent.inverse();
        let handedness = axes[0].cross(axes[1]).dot(axes[2]).signum();
        let axle = parent_from_hull.transform_vector3(Vec3::X) * handedness;
        Ok(Self {
            rest,
            aft: parent_from_hull.transform_vector3(Vec3::Z),
            up: parent_from_hull.transform_vector3(Vec3::Y),
            axle: axle.try_normalize().ok_or(GearFrameFault)?,
        })
    }

    #[cfg(feature = "dev_ui")]
    pub(crate) fn rest(&self) -> Transform {
        self.rest
    }

    /// The node with its origin `moved` `(z, y)` in the hull's side plane (m) and turned by `angle`
    /// about the hull's lateral axis. A hull-fixed node moves by zero.
    pub(crate) fn pose(&self, moved: Vec2, angle: f32) -> Transform {
        let moved = self.aft * moved.x + self.up * moved.y;
        gear_transform(&self.rest, moved, self.axle, angle)
    }
}

/// Compose the authored parent chain before transform propagation. `None` names a node outside
/// this hull; a linked ancestor without its authored transform is a construction bug.
pub(crate) fn hull_from_parent(
    node: Entity,
    hull: Entity,
    parents: &Query<&ChildOf>,
    transforms: &Query<&Transform>,
) -> Option<Affine3A> {
    let mut chain = Vec::new();
    let mut current = parents.get(node).ok()?.parent();
    while current != hull {
        chain.push(current);
        current = parents.get(current).ok()?.parent();
    }
    Some(chain.iter().rev().fold(Affine3A::IDENTITY, |frame, &entity| {
        frame * transforms.get(entity).expect("every glTF ancestor in the hull hierarchy keeps its authored Transform").compute_affine()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FIXTURE: a link pitch (m).
    const PITCH: f32 = 0.130;
    /// FIXTURE: a belt origin and a sprocket datum (rad), neither a round number, so a term that
    /// dropped out of the rate math shows.
    const ORIGIN: f32 = 1.5199;
    const FIRST_SHOE: f32 = 0.0163;

    /// The game and sandbox pose wheels in their actual parent frame. The hull-space rim
    /// motion must keep its direction through a flipped node and rotated/scaled parent; a
    /// post-multiplied spin or a parent-local X axis breaks this invariant.
    #[test]
    fn a_bound_wheel_rotates_about_the_hull_axis_in_its_parent_frame() {
        let parent = Transform {
            translation: Vec3::new(0.3, 0.2, -0.4),
            rotation: Quat::from_rotation_z(0.4),
            scale: Vec3::splat(0.8),
        }
        .compute_affine();
        let rest = Transform {
            translation: Vec3::new(1.0, 0.5, 0.0),
            rotation: Quat::from_rotation_y(std::f32::consts::PI),
            scale: Vec3::splat(0.7),
        };
        let frame = GearFrame::new(rest, parent).expect("uniform fixture parent frame");
        let (moved, angle) = (Vec2::new(-0.02, 0.045), -0.7); // Fixture travel (m) and spin (rad).
        let point = Vec3::new(0.0, -0.4, 0.0);
        let axle = parent.transform_point3(rest.translation);
        let before = parent.transform_point3(rest.transform_point(point));
        let expected = axle
            + Quat::from_rotation_x(angle) * (before - axle)
            + Vec3::new(0.0, moved.y, moved.x);
        let after = parent.transform_point3(frame.pose(moved, angle).transform_point(point));
        assert!((after - expected).length() < 1e-5);
        assert!(
            GearFrame::new(
                rest,
                Transform::from_scale(Vec3::new(1.0, 2.0, 1.0)).compute_affine()
            )
            .is_err()
        );
    }

    /// The rolling wheels turn the way a wheel turns: driving forward scrolls the belly toward `+z`,
    /// so the wheel's CONTACT POINT must travel `+z` with it, and the arc it sweeps must equal the
    /// belt travel exactly — that is what "no visible slip on flat ground" means numerically.
    #[test]
    fn a_rolling_wheel_matches_the_ground_it_rolls_on() {
        let radius = 0.41;
        let travel = 0.37;
        let angle = spin_angle(travel as f64, radius);
        assert!(
            angle < 0.0,
            "positive travel must turn the wheel negatively"
        );
        assert!(
            ((-angle * radius) - travel).abs() < 1e-5,
            "the swept arc must equal the belt travel",
        );
        // The bottom of the wheel really does move toward +z under that rotation.
        let bottom = Quat::from_rotation_x(angle) * Vec3::new(0.0, -radius, 0.0);
        assert!(bottom.z > 0.0, "the contact point went the wrong way");
        // And travel that wraps many revolutions still lands on the same angle as the wrapped one.
        let laps = travel as f64 + 7.0 * f64::from(radius) * std::f64::consts::TAU;
        assert!((spin_angle(laps, radius) - angle).abs() < 1e-4);
    }

    /// The composition rule, against the two things the export has actually shipped: a baked 180° Y
    /// rotation and a non-unit scale. Travel must stay the hull's, spin must stay about the
    /// HULL's lateral axis (not the node's flipped one), the scale must survive, and the node ORIGIN
    /// — the hand-corrected axle — must not move when only the spin changes.
    #[test]
    fn a_flipped_scaled_node_still_travels_with_the_hull_and_spins_about_the_axle() {
        let rest = Transform {
            translation: Vec3::new(1.67, 0.51, -1.88),
            rotation: Quat::from_rotation_y(std::f32::consts::PI),
            scale: Vec3::splat(0.8),
        };
        let (moved, angle) = (Vec3::new(0.0, 0.045, -0.02), -0.7);
        let posed = gear_transform(&rest, moved, Vec3::X, angle);

        assert_eq!(posed.scale, rest.scale, "the authored scale must survive");
        assert_eq!(
            posed.translation,
            rest.translation + moved,
            "travel is the hull's and nothing else",
        );
        // The node origin (the axle) is exactly the translation — spin does not move it.
        let spun_only = gear_transform(&rest, moved, Vec3::X, angle * 3.0);
        assert_eq!(spun_only.translation, posed.translation);
        // The game's hull-fixed entry point carries the captured REST translation verbatim:
        // overwriting it drags the node to the tank origin at phase zero.
        assert_eq!(
            gear_transform(&rest, Vec3::ZERO, Vec3::X, angle).translation,
            rest.translation
        );

        // The visible rotation is a pure `angle` about the hull's +x, composed onto the rest pose —
        // NOT about the node's own (flipped) x. Post-multiplying would give the opposite sense.
        let want = Quat::from_rotation_x(angle) * rest.rotation;
        assert!(posed.rotation.angle_between(want) < 1e-5);
        let wrong = rest.rotation * Quat::from_rotation_x(angle);
        assert!(
            posed.rotation.angle_between(wrong) > 1.0,
            "the flip makes the two conventions genuinely different - that is the point",
        );
        // Concretely: a point on the rim still sweeps the right way in hull space.
        let rim = |t: &Transform| t.transform_point(Vec3::new(0.0, -0.4, 0.0)) - t.translation;
        assert!(
            rim(&posed).z > rim(&rest).z,
            "the bottom of the wheel must move toward +z",
        );
    }

    /// The sprocket turns with the belt: at any travel, negative or many circuits long, the declared
    /// place lies on the middle of a link that wears the list's FIRST shoe, half a tooth from both its
    /// pins. The drawn sprocket relies on it: a spin of the wrong sign, rate or offset drives a tooth
    /// through a link, and one that drifts by a tooth puts a horned shoe's tooth under a plain one.
    #[test]
    fn the_declared_place_rides_the_middle_of_a_first_shoe_at_any_travel() {
        use crate::track::contact::forces::{material_link, phase_decompose};
        // FIXTURE: a list's length, and links and teeth it divides.
        for (listed, links, teeth) in [(2_usize, 14_usize, 6_u32), (3, 21, 9), (5, 20, 10)] {
            let tooth = std::f32::consts::TAU / teeth as f32;
            // Quarter pitches over several circuits each way, and a long session.
            let near = (-300..300).map(|step| f64::from(step) * 0.25);
            for pitches in near.chain([-40_000.75, 50_000.5]) {
                let travel = pitches * f64::from(PITCH);
                // A spin of `θ` about the hull's `+x` takes a side-plane angle to `angle − θ`.
                let place = FIRST_SHOE - sprocket_angle(travel, PITCH, teeth, ORIGIN, FIRST_SHOE);
                // The belt's own answer: chord `i` starts `i` pitches and the phase's remainder past
                // the origin, one tooth a pitch around the sprocket.
                let (wraps, offset) = phase_decompose(travel, PITCH);
                let along = (place - ORIGIN) / tooth - offset / PITCH;
                let chord = along.floor();
                assert!(
                    (along - chord - 0.5).abs() < 1e-3,
                    "{links} links, {teeth} teeth, {pitches} pitches: the place lies {} of the way \
                     along a link",
                    along - chord
                );
                let link = material_link(chord as usize, wraps, links);
                assert_eq!(
                    link % listed,
                    0,
                    "{links} links, {teeth} teeth, {pitches} pitches: the place lies on link {link}"
                );
            }
        }
    }
}
