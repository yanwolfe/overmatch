//! The narrow phase's settings and length unit as the game runs them: one value each, which
//! `net::physics::extensions` installs and every reader of its touching distance outside a world
//! takes, so that distance is one number.

use avian3d::prelude::{NarrowPhaseConfig, PhysicsLengthUnit};

/// Avian's narrow-phase settings with contact recycling off (`OVERMATCH_PATCH.md`, Contact
/// recycling).
pub fn config() -> NarrowPhaseConfig {
    NarrowPhaseConfig {
        recycle_distance: 0.0,
        ..Default::default()
    }
}

/// The length unit Avian scales its tolerances by: Avian's own, which the game leaves as it is.
pub fn length_unit() -> PhysicsLengthUnit {
    PhysicsLengthUnit::default()
}

/// The gap inside which the narrow phase holds two bodies touching, m: [`config`]'s contact
/// tolerance at [`length_unit`]. A construction's siting reads it as its ground line
/// (`construction::breakage::Site`), so a changed tolerance or unit re-classes chunks on every site
/// and moves `net::protocol::PROTOCOL_REV`.
pub fn touching_distance() -> f32 {
    config().contact_tolerance * length_unit().0
}
