//! The narrow phase's settings and length unit as the game runs them: one value each, which
//! `net::physics::extensions` installs and every reader of its touching distance outside a world
//! takes, so that distance is one number; and which pairs keep their contacts from step to step.
//!
//! KEPT CONTACTS. While two bodies hardly move on each other Avian can keep the contact points it
//! last found between them and take only their depth anew (contact recycling:
//! `NarrowPhaseConfig::recycle_distance` and `recycle_angle`, its own values here). A heap comes to
//! rest by it. Found anew each step, a still piece stands each step on other points, none of which
//! starts with the push the last ones held, and the heap creeps (MEASURED 2027-01-02, fallen houses
//! at rest after 70 s: 1 of 9 found anew, 9 of 9 kept, the same starts; 29 of 30 by the rule
//! below).
//!
//! Avian's test for it reads the motion of the two bodies and nothing else that the query reads, so
//! the game keeps the contacts only of a pair where nothing else changes: [`keep`] has the rule,
//! and [`forget_reshaped`] the one shape that changes in place.

use avian3d::collision::contact_types::ContactId;
use avian3d::collision::narrow_phase::NarrowPhaseSystems;
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSliceMut};

use super::contact_reduction::{ReducibleContacts, reduce_contacts};

/// Installs the rule of kept contacts.
pub(super) fn plugin(app: &mut App) {
    app.get_schedule_mut(PhysicsSchedule)
        .expect("avian_ext::plugin is added after Avian's PhysicsPlugins")
        .add_systems((
            forget_reshaped.in_set(NarrowPhaseSystems::First),
            keep.in_set(NarrowPhaseSystems::Last)
                .before(reduce_contacts),
        ));
}

/// Avian's narrow-phase settings, its own values.
pub fn config() -> NarrowPhaseConfig {
    NarrowPhaseConfig::default()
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

/// Before the narrow phase: what lies on a collider whose shape changed meets the new one, however
/// still it lies. Crushed rubble raises its bed so (`crate::fill`).
fn forget_reshaped(
    mut graph: ResMut<ContactGraph>,
    reshaped: Query<Entity, Changed<Collider>>,
    mut pairs: Local<Vec<ContactId>>,
) {
    for collider in &reshaped {
        pairs.extend(graph.contact_edges_with(collider).map(|edge| edge.id));
    }
    for pair in pairs.drain(..) {
        let (_, pair) = (graph.get_mut_by_id(pair)).expect("an edge's contact has its pair");
        pair.recycling_cache = None;
    }
}

/// A body as [`keep`] reads it.
type Body = (
    &'static RigidBody,
    Has<ReducibleContacts>,
    &'static Position,
    &'static Rotation,
    &'static ComputedCenterOfMass,
    &'static LinearVelocity,
    &'static AngularVelocity,
);

/// A body as it moves now, and its turn since a pair's contacts were found.
struct Side {
    centre: Vec3,
    turn: Quat,
    linear: Vec3,
    angular: Vec3,
}

impl Side {
    /// Where the body's mark at `anchor`, its arm when it was found, is now, and its velocity.
    fn mark(&self, anchor: Vec3) -> (Vec3, Vec3) {
        let arm = self.turn * anchor;
        (self.centre + arm, self.linear + self.angular.cross(arm))
    }
}

/// After the narrow phase: which pairs may keep their contacts into the next step, and where the
/// kept points are now and how fast they close, which Avian leaves as it last found them.
///
/// A pair may where each of its bodies is static or carries [`ReducibleContacts`], whose colliders
/// never move on their body, and no hook edits its contacts. So a tank's pairs are found each step,
/// for its turret turns on its hull, and so are its belts' and a standing construction's, whose
/// hooks read this step's state.
///
/// A point's place is midway between its marks on the two bodies, as in one newly found; the solver
/// goes on pushing them at the arms it was found with.
fn keep(mut graph: ResMut<ContactGraph>, bodies: Query<Body>) {
    (graph.active_pairs_mut()).par_splat_map_mut(ComputeTaskPool::get(), None, |_, pairs| {
        for pair in pairs {
            // None where the body's colliders may move on it.
            let side = |body: Option<Entity>, found: Quat| {
                let (body, marked, position, rotation, com, linear, angular) =
                    bodies.get(body?).ok()?;
                (body.is_static() || marked).then_some(Side {
                    centre: position.0 + rotation.0 * com.0,
                    turn: rotation.0 * found.inverse(),
                    linear: linear.0,
                    angular: angular.0,
                })
            };
            let hooked = pair.flags.contains(ContactPairFlags::MODIFY_CONTACTS);
            let sides = (pair.recycling_cache.as_ref().filter(|_| !hooked)).and_then(|found| {
                let one = side(pair.body1, found.rotation1)?;
                Some((one, side(pair.body2, found.rotation2)?))
            });
            let Some((one, two)) = sides else {
                pair.recycling_cache = None;
                continue;
            };
            for manifold in &mut pair.manifolds {
                for point in &mut manifold.points {
                    let (at1, moves1) = one.mark(point.anchor1);
                    let (at2, moves2) = two.mark(point.anchor2);
                    point.point = at1.midpoint(at2);
                    point.normal_speed = (moves2 - moves1).dot(manifold.normal);
                }
            }
        }
    });
}
