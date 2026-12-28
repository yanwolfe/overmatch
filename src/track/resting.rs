//! The belts of a tank that stands on flat ground and never moves: the Garage's, and the one the tank
//! build works out the shade of ([`crate::kind::stance`]). The Garage's root carries a kind and a look
//! and nothing of the simulation, so [`super::view`] binds no rig to it.
//!
//! The shoes lie where the game's own wrap lays them round the running gear at rest, and each
//! sprocket is turned to them as the rig turns it at every phase. The road wheels, their arms and the
//! idlers keep their authored pose, which is the rest pose.

use bevy::ecs::system::SystemParam;
use bevy::math::Affine3A;
use bevy::prelude::*;

use super::belt_draw::BeltAssets;
use super::circles::EndWheel;
use super::contact::envelope::FlatRest;
use super::contact::forces::PROBE_REACH;
use super::gear_phase::{GearFrame, hull_from_parent, sprocket_angle};
use super::link_view::{BeltFrames, ShoeBelt, Stragglers, shoe_frames, spawn_belt};
use super::rig_geom::nodes_field;
use super::side::{PerSide, Side};
use super::wrap::{self, WrapInput, WrapSideInput};
use crate::kind::{Kind, Look};
use crate::tank_slot::Slot;

/// Where every shoe of `kind`'s belts lies on level ground, the model at rest above it, in the
/// model's frame.
pub(crate) fn lie(kind: &Kind) -> PerSide<BeltFrames> {
    let (links, gear) = (kind.sheet().track.link_count, kind.running_gear());
    let geom = gear.geometry();
    let pitch = geom.belt_len() / links as f32;
    let laid = wrap::step(
        &WrapInput {
            // Fresh filters start at their targets, so no time passes.
            dt: 0.0,
            affine: Affine3A::from_translation(Vec3::Y * geom.hull_rest_y),
            belt_len: geom.belt_len(),
            count: links,
            pitch,
            face_offset: gear.face_offset(),
            probe_reach: PROBE_REACH,
            reference: false,
            sides: Side::ALL.map(|side| WrapSideInput {
                circles: geom.rest.get(side),
                plane_x: geom.side_plane_x(side),
                lateral_stations: geom.grip_stations(side),
                phase: 0.0,
            }),
        },
        &FlatRest,
        &mut Default::default(),
    );
    let shoes = shoe_frames(geom);
    let belt = |side| {
        let mut frames = BeltFrames::new(*shoes.get(side), geom.link_center_x(side), links);
        frames.fit(&laid[side.index()].joints, 0.0, pitch, Stragglers::Keep);
        frames
    };
    PerSide::new(belt(Side::Left), belt(Side::Right))
}

#[derive(SystemParam)]
pub(crate) struct RestingBelts<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    transforms: Query<'w, 's, &'static Transform>,
    /// A mesh leaf may share its node's name, and is not the part.
    parts: Query<'w, 's, &'static Name, Without<Mesh3d>>,
    assets: BeltAssets<'w>,
    commands: Commands<'w, 's>,
}

impl RestingBelts<'_, '_> {
    /// Hang both belts on the tank `root` in `slot`, whose scene has landed as `landed`. It stands its
    /// `RigGeom::hull_rest_y` above its ground, level.
    pub(crate) fn hang(
        &mut self,
        root: Entity,
        landed: &[Entity],
        kind: &Kind,
        look: &Look,
        slot: &Slot,
    ) {
        let (track, geom) = (&kind.sheet().track, kind.running_gear().geometry());
        let pitch = geom.belt_len() / track.link_count as f32;

        let mut turned = [false; 2];
        for &node in landed {
            let side = (self.parts.get(node).ok())
                .and_then(|name| track.sprocket.nodes.side_of(name.as_str()));
            let Some(side) = side.map(|side| Side::ALL[side]) else {
                continue;
            };
            let rest = *(self.transforms.get(node))
                .expect("a landed glTF node keeps its authored Transform");
            let parent = hull_from_parent(node, root, &self.parents, &self.transforms)
                .expect("a landed scene hangs from the root it was spawned for");
            let frame = GearFrame::new(rest, parent)
                .unwrap_or_else(|fault| panic!("{}: sprocket {node:?}: {fault}", kind.file()));
            let origin = geom.belt_origin_angle(side);
            let first_shoe = track.sprocket.first_shoe_rad.get(side);
            let angle = sprocket_angle(0.0, pitch, geom.teeth, origin, first_shoe);
            self.commands
                .entity(node)
                .insert(frame.pose(Vec2::ZERO, angle));
            turned[side.index()] = true;
        }
        assert_eq!(
            turned,
            [true; 2],
            "{}: {} names nodes the view glb does not carry; export both sprockets",
            kind.file(),
            nodes_field(EndWheel::Sprocket)
        );

        for (side, frames) in Side::ALL.into_iter().zip(lie(kind).0) {
            let draw = self.assets.draw(look.shoes(), side, &frames, slot);
            let belt = spawn_belt(&mut self.commands, look, side, root, frames, draw);
            (self.commands.entity(belt).entry::<ShoeBelt>()).and_modify(|mut belt| belt.pin(0));
        }
    }
}
