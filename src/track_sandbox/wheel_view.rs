//! The sandbox's RUNNING-GEAR RENDER LAYER: the glb's own wheel nodes, driven by the belt.
//!
//! The rig's wheel entities ([`super::RigWheel`] + [`super::Suspension`]) carry no mesh — the kind's
//! glb draws the visible running gear, and its wheel/sprocket/idler nodes are a SEPARATE set of
//! entities. Left untouched, the suspension articulates a number nothing renders and the wheels sit
//! frozen while the shoes scroll past them: the tank looks like it is skating.
//! This module closes that loop. It binds the glb nodes by name, remembers each one's authored
//! REST transform, and rewrites their local transforms every frame from the two belt facts the rest
//! of the sandbox already computes — [`super::Suspension::lift`] (travel, which moves a wheel and
//! turns its arm) and the belt phase in the hull's [`crate::track::sim::TrackDrive`] (rotation).
//!
//! # What is here, and what is not
//!
//! The PHASE LAW is not here. Which angle a road wheel, an idler or a sprocket must carry for a
//! given belt travel — the three rolling radii, the sprocket's tooth lock and its seat under the
//! first shoe, and the pose composition that survives a baked flip — all lives in
//! [`crate::track::gear_phase`], shared verbatim with the game's `track::view`. Read that module for
//! the derivation and its receipts; what follows is only what BINDING the sandbox's scene needs.
//!
//! # Why the phase, and never a separately-integrated angle
//!
//! [`super::link_view`] places the shoes from that phase; so does the belt line; so must the
//! wheels. Reading the SAME accumulator is what makes the three agree by construction instead of by
//! tuning: there is no second integrator to drift, no reset to miss, and a paused sim freezes the
//! wheels and the shoes on the same value.
//!
//! The one number that is NOT shared between the roles is the radius, and getting it from "the
//! wheel's radius" is how a running gear ends up visibly slipping. Road wheels roll on the declared
//! tread ([`crate::spec::WheelTread`]); the idler is toothless but WRAPPED, so it turns at the
//! PIN-LINE radius the route wraps it with; the sprocket is not a radius at all but a tooth count.
//! See [`crate::track::gear_phase`].
//!
//! ## Why the teeth stay locked to the pins
//!
//! Measured end to end on the shipped Tiger — the pins [`super::ConformedBelts`] actually places the
//! shoes on, against the rotation this module actually writes — the nearest tip sits within a
//! fraction of a degree of the exact half tooth, on BOTH sides, in both drive directions, and it
//! STAYS there: the wrap spaces its pins at the MATERIAL pitch, not the drawn one
//! ([`crate::track::wrap::station_params`]). `belt`'s
//! `the_wrap_view_keeps_its_pins_seated_over_three_hundred_metres` pins the seated wrap.
//!
//! # Binding, and why it composes the whole transform chain
//!
//! The spec's `roadwheels` (each wheel and its arm), `track.sprocket.nodes` and `track.idler.nodes`
//! address the nodes.
//! [`bind_gear_nodes`] composes every transform between the hull body and the
//! node's parent, expresses the hull's own up/lateral axes in that parent space, and keeps the
//! node's authored local `T·R·S` verbatim as the pose everything is written ON TOP of. A baked 180°
//! Y flip or a non-unit scale therefore changes nothing: travel is still in the hull's side plane,
//! spin is still about the hull's lateral axis, and the authored scale survives.

use bevy::prelude::*;

use crate::track::gear_phase::{GearFrame, hull_from_parent, spin_angle, sprocket_angle};

use super::{Hull, ONE_HULL, Side, StationAddress, Suspension, VizLayers};
use crate::kind::Kind;
use crate::spec::{RoadwheelSpec, TankSpec};

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            bind_gear_nodes,
            drive_running_gear
                .after(bind_gear_nodes)
                // The travel it reads is written there, and the shoes are placed from the same
                // phase right after — landing between them keeps wheel, belt line and shoe on one
                // generation of the state.
                .after(super::belt::articulate_wheels_field),
        ),
    );
}

// ---------------------------------------------------------------------------------------------
// The bound nodes
// ---------------------------------------------------------------------------------------------

/// What the sheet names a running-gear node as.
///
/// Shared with mesh layering so the authored running gear is excluded from static hull layers.
#[derive(Clone, Copy)]
pub(super) enum AuthoredGear<'a> {
    Road(&'a RoadwheelSpec),
    /// The arm this road wheel swings on.
    Arm(&'a RoadwheelSpec),
    Sprocket,
    Idler,
}

/// What a bound glb node is, with what its pose is derived from.
#[derive(Clone, Copy)]
enum GearRole {
    /// A sprung road wheel: rises and falls with its suspension carrier `station`, rolls on the shoe
    /// faces at its tread's radius (m).
    Road {
        station: Entity,
        rolling_radius: f32,
    },
    /// The arm the wheel of `station` hangs on: turns about its own origin, the pivot.
    Arm { station: Entity },
    /// The drive sprocket: hull-fixed, TOOTH-LOCKED to the belt (see the module doc), at the sheet's
    /// place for the list's first shoe (rad).
    Sprocket { first_shoe: f32 },
    /// The idler: hull-fixed, wrapped, so it turns at the pin-line radius.
    Idler,
}

/// One glb running-gear node, bound to the belt.
///
/// `pub(super)` only so `mod.rs`'s mesh-visibility mirror can find these entities — everything else
/// about them is this module's business.
#[derive(Component)]
pub(super) struct GearNode {
    side: Side,
    role: GearRole,
    /// The checked authored parent-space pose shared with the game's track view.
    frame: GearFrame,
}

/// The running-gear node explicitly addressed by the spec, shared with mesh layering.
pub(super) fn authored_gear<'a>(
    spec: &'a TankSpec,
    name: &str,
) -> Option<(Side, AuthoredGear<'a>)> {
    for wheel in &spec.roadwheels {
        let gear = if wheel.node == name {
            AuthoredGear::Road(wheel)
        } else if wheel.arm == name {
            AuthoredGear::Arm(wheel)
        } else {
            continue;
        };
        let side = match wheel.side {
            crate::tank::TrackSide::Left => Side::Left,
            crate::tank::TrackSide::Right => Side::Right,
        };
        return Some((side, gear));
    }
    for (nodes, gear) in [
        (&spec.track.sprocket.nodes, AuthoredGear::Sprocket),
        (&spec.track.idler.nodes, AuthoredGear::Idler),
    ] {
        if let Some(side) = nodes.side_of(name) {
            return Some((Side::ALL[side], gear));
        }
    }
    None
}

/// Bind every unbound glb running-gear node.
///
/// A full scan of NAMED-but-unbound entities rather than an `Added<Name>` filter, deliberately:
/// `Added` gets exactly ONE chance, and the scan re-binds a hot-reloaded scene for free. A few
/// hundred string compares a frame is not a price worth a race.
fn bind_gear_nodes(
    mut commands: Commands,
    unbound: Query<(Entity, &Name, &Transform), Without<GearNode>>,
    parents: Query<&ChildOf>,
    transforms: Query<&Transform>,
    stations: Query<(Entity, &StationAddress, &Suspension)>,
    hull: Query<(Entity, &Kind), With<Hull>>,
    viz: Res<VizLayers>,
) {
    let (hull, kind) = hull.single().expect(ONE_HULL);
    let sheet = kind.sheet();
    let carrier = |wheel: &RoadwheelSpec| {
        let mut matches = (stations.iter()).filter(|(_, address, _)| address.0 == wheel.node);
        let (station, _, suspension) = matches
            .next()
            .expect("every spec roadwheel spawns its addressed suspension carrier with the hull");
        assert!(
            matches.next().is_none(),
            "one suspension carrier is spawned per spec roadwheel address"
        );
        (station, suspension)
    };
    for (entity, name, local) in &unbound {
        let Some((side, gear)) = authored_gear(sheet, name.as_str()) else {
            continue;
        };
        // The node must live under the hull body — the rig's own frame. A node found anywhere else
        // is not part of this tank (another scene's), and writing hull-local travel
        // into it would fling it across the world.
        let Some(hull_from_parent) = hull_from_parent(entity, hull, &parents, &transforms) else {
            continue;
        };
        let frame = GearFrame::new(*local, hull_from_parent)
            .unwrap_or_else(|fault| panic!("{}: running-gear node {name}: {fault}", kind.file()));
        let role = match gear {
            AuthoredGear::Road(wheel) => {
                let (station, suspension) = carrier(wheel);
                // ASSUMED numerical tolerance: a millimetre of slack for the scene/bake f32 transform
                // round trip.
                let residual = suspension
                    .axle_rest
                    .distance(hull_from_parent.transform_point3(local.translation));
                assert!(
                    residual <= 1e-3,
                    "running gear: {name} scene/bake station residual {residual} m exceeds the transform round-trip tolerance"
                );
                GearRole::Road {
                    station,
                    rolling_radius: wheel.tread.radius,
                }
            }
            AuthoredGear::Arm(wheel) => GearRole::Arm {
                station: carrier(wheel).0,
            },
            AuthoredGear::Sprocket => GearRole::Sprocket {
                first_shoe: sheet.track.sprocket.first_shoe_rad.get(side),
            },
            AuthoredGear::Idler => GearRole::Idler,
        };
        commands.entity(entity).insert((
            GearNode { side, role, frame },
            // EXPLICIT, never `Inherited`: the `2` layer is the running gear's own switch, and it
            // is seeded here as well as in `apply_mesh_visibility` so a freshly-bound node is correct
            // on the very frame it appears — before that every-frame mirror next runs and takes over
            // re-asserting it. `Visible` rather than `Inherited` is the same override the shoes take
            // (`link_view`):
            // now that the wheels really are separate scene nodes, "model off, running gear on" is
            // a state the layers can express.
            if viz.wheels {
                Visibility::Visible
            } else {
                Visibility::Hidden
            },
        ));
    }
}

// ---------------------------------------------------------------------------------------------
// The drive
// ---------------------------------------------------------------------------------------------

/// Pose every bound node from this frame's suspension travel and belt phase.
///
/// Written in the node's own LOCAL transform, so the hull's physics-interpolated pose carries the
/// whole running gear: a wheel can no more lag the tank it is bolted to than a shoe can.
fn drive_running_gear(
    viz: Res<VizLayers>,
    hull: Query<(&crate::track::sim::TrackDrive, &Kind), With<Hull>>,
    stations: Query<&Suspension>,
    mut gear: Query<(&GearNode, &mut Transform)>,
) {
    let (drive, kind) = hull.single().expect(ONE_HULL);
    let geom = kind.running_gear().geometry();
    for (node, mut transform) in &mut gear {
        if !viz.running_gear {
            // The authored pose, not the last driven one: the layer's OFF state is the model as
            // Blender ships it, which is exactly the A/B you want against the derived rest gear.
            transform.set_if_neq(node.frame.rest());
            continue;
        }
        let travel = drive.sides[node.side.index()].phase;
        let hung = |station| {
            let suspension = (stations.get(station))
                .expect("the sandbox's bound suspension carrier lives with its hull");
            let arm = geom.rest.get(node.side).arm(suspension.station);
            (arm, suspension.lift)
        };
        let (moved, angle) = match node.role {
            GearRole::Road {
                station,
                rolling_radius,
            } => {
                let (arm, lift) = hung(station);
                (arm.moved(lift), spin_angle(travel, rolling_radius))
            }
            GearRole::Arm { station } => {
                let (arm, lift) = hung(station);
                (Vec2::ZERO, arm.turned(lift))
            }
            GearRole::Sprocket { first_shoe } => (
                Vec2::ZERO,
                sprocket_angle(
                    travel,
                    geom.pitch,
                    geom.teeth,
                    // Re-derived every frame, never cached at bind: a retune changes the tooth
                    // count live, which moves the sprocket's pitch circle and with it the tangent
                    // point zero phase seats pin 0 on.
                    geom.belt_origin_angle(node.side),
                    first_shoe,
                ),
            ),
            // WRAPPED, not rolled over, so it turns at the pin line (see the module doc).
            GearRole::Idler => (
                Vec2::ZERO,
                spin_angle(travel, geom.rest.get(node.side).idler().1),
            ),
        };
        transform.set_if_neq(node.frame.pose(moved, angle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sandbox and its mesh layers must follow arbitrary authored addresses, including side
    /// membership and which wheel an arm carries. FIXTURE DATA: renamed entries of the fixture
    /// sheet; none of the names encodes a role. A mutant retaining the export's name patterns binds
    /// none of these stations.
    #[test]
    fn running_gear_roles_follow_the_authored_addresses() {
        let mut spec = crate::track::rig_geom::fixture_sheet();
        let old = spec.roadwheels[0].node.clone();
        spec.roadwheels[0].node = "axle-a".into();
        spec.roadwheels[0].side = crate::tank::TrackSide::Right;
        spec.roadwheels[0].arm = "crank-a".into();
        spec.track.sprocket.nodes.left = "drive-a".into();
        spec.track.idler.nodes.right = "tension-a".into();
        let Some((Side::Right, AuthoredGear::Road(wheel))) = authored_gear(&spec, "axle-a") else {
            panic!("a right road wheel");
        };
        assert_eq!(wheel.node, "axle-a");
        let Some((Side::Right, AuthoredGear::Arm(wheel))) = authored_gear(&spec, "crank-a") else {
            panic!("a right swing arm");
        };
        assert_eq!(wheel.node, "axle-a");
        assert!(matches!(
            authored_gear(&spec, "drive-a"),
            Some((Side::Left, AuthoredGear::Sprocket))
        ));
        assert!(matches!(
            authored_gear(&spec, "tension-a"),
            Some((Side::Right, AuthoredGear::Idler))
        ));
        assert!(authored_gear(&spec, &old).is_none());
        assert!(authored_gear(&spec, "decoration").is_none());
    }
}
