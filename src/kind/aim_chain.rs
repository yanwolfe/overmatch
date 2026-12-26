//! Every peer can pose a tank's aim. A client places the gunner's yaw and pitch from the streamed
//! servo angles alone (`ServoAngles`), so nothing else that moves may stand between them and the
//! hull.

use std::collections::BTreeSet;

use crate::bake::TankGeometry;
use crate::spec::TankSpec;

pub(super) enum AimChainFault {
    NoGunner,
    /// This part moves the axis named by `field`, and no servo angle says by how much.
    Unstreamed {
        field: &'static str,
        axis: String,
        ancestor: String,
    },
}

impl std::fmt::Display for AimChainFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoGunner => f.write_str("gunner_yaw / views[Gunner].node: no gunner's rig"),
            Self::Unstreamed {
                field,
                axis,
                ancestor,
            } => write!(
                f,
                "{field} {axis:?}: moving ancestor {ancestor:?} is no servo"
            ),
        }
    }
}

/// Admit `spec`'s aim chain over the hierarchy of its model.
pub(super) fn admit(spec: &TankSpec, geometry: &TankGeometry) -> Result<(), AimChainFault> {
    let (yaw, pitch) = spec.gunner_aim().ok_or(AimChainFault::NoGunner)?;
    let moving: BTreeSet<_> = spec.articulated_nodes().collect();
    for (field, axis) in [("gunner_yaw", yaw), ("views[Gunner].node", pitch)] {
        let mut parent = geometry.nodes[geometry.by_name[axis]].parent;
        while let Some(index) = parent {
            let node = &geometry.nodes[index];
            if moving.contains(node.name.as_str()) && !spec.servos.contains_key(&node.name) {
                return Err(AimChainFault::Unstreamed {
                    field,
                    axis: axis.to_owned(),
                    ancestor: node.name.clone(),
                });
            }
            parent = node.parent;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use bevy::prelude::*;

    use super::*;
    use crate::bake::NodeGeometry;
    use crate::spec::ViewKind;

    /// A client can compose static frames and streamed servos, and cannot invent a road wheel's
    /// motion: a gate that let one stand over an aim axis would draw the gun off its true line.
    #[test]
    fn an_aim_chain_moves_by_servos_alone() {
        for (concealed, servo) in [None, Some("yaw"), Some("pitch")]
            .into_iter()
            .flat_map(|axis| [false, true].map(|servo| (axis, servo)))
        {
            let (spec, geometry, moving) = fixture(concealed, servo);
            match admit(&spec, &geometry) {
                Ok(()) => assert!(concealed.is_none() || servo, "{concealed:?} is let through"),
                Err(fault) => {
                    assert!(concealed.is_some() && !servo, "{fault}");
                    assert!(fault.to_string().contains(&moving), "{fault}");
                }
            }
        }
    }

    /// A sheet and node table whose moving part, named last, stands over the `concealed` axis: a
    /// declared servo, or a road wheel.
    fn fixture(concealed: Option<&str>, servo: bool) -> (TankSpec, TankGeometry, String) {
        // Fixture sheet supplies declarations; the inline node table supplies only this gate's
        // hierarchy. No vehicle's geometry, identity or authored magnitudes are pass conditions.
        let mut spec: TankSpec = crate::provenance::from_shipped_str(
            "fixture.tank.ron",
            crate::kind::index::TANK_SHEETS[0].1,
        )
        .unwrap();
        let moving = if servo {
            let name = "fixture hidden yaw";
            spec.servos.insert(
                name.into(),
                ron::from_str(
                    r#"(
                role: Yaw,
                drive: Hand(hand_rate: (1.0, Fixture("fixture angular rate"))),
                travel: Continuous,
                requires: [Gunner],
            )"#,
                )
                .unwrap(),
            );
            name.to_owned()
        } else {
            spec.roadwheels[0].node.clone()
        };
        let yaw = spec.gunner_yaw.as_ref().unwrap();
        let pitch = &spec.views[&ViewKind::Gunner].node;
        let node = |name: &str, parent| NodeGeometry {
            name: name.into(),
            parent,
            transform: Transform::IDENTITY,
            root_position: Vec3::ZERO,
            root_rotation: Quat::IDENTITY,
            root_scale: Vec3::ONE,
            primitives: vec![],
        };
        let nodes = vec![
            node("fixture root", None),
            node("fixture static frame", Some(0)),
            node(yaw, Some(if concealed == Some("yaw") { 4 } else { 1 })),
            node(pitch, Some(if concealed == Some("pitch") { 4 } else { 2 })),
            node(
                &moving,
                Some(if concealed == Some("pitch") { 2 } else { 1 }),
            ),
        ];
        let by_name = nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.name.clone(), i))
            .collect();
        let geometry = TankGeometry {
            nodes,
            by_name,
            roadwheels: vec![],
            collision_proxies: vec![],
            ballistic_volumes: vec![],
        };
        (spec, geometry, moving)
    }
}
