//! The narrow phase's settings as the game runs it: one value, which `net::physics::extensions`
//! installs and every reader of its touching distance outside a world takes, so that distance is
//! one number.

use avian3d::prelude::{NarrowPhaseConfig, PhysicsLengthUnit};

/// Avian's narrow-phase settings with contact recycling off (`OVERMATCH_PATCH.md`, Contact
/// recycling).
pub fn config() -> NarrowPhaseConfig {
    NarrowPhaseConfig {
        recycle_distance: 0.0,
        ..Default::default()
    }
}

/// The gap inside which the narrow phase holds two bodies touching, m: [`config`]'s contact
/// tolerance at the length unit, which the game leaves at Avian's. A construction's siting reads it
/// as its ground line (`construction::breakage::Site`), so a changed tolerance re-classes chunks on
/// every site and moves `net::protocol::PROTOCOL_REV`.
pub fn touching_distance() -> f32 {
    config().contact_tolerance * PhysicsLengthUnit::default().0
}
