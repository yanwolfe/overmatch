//! The tank on the Garage's stand: the one the player has picked, as its files draw it. It is no
//! [`Tank`](crate::tank::Tank) and nothing of the simulation knows it: a [`Kind`] in its look, set
//! down on its belts where the room's file says, by the middle of its length.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use super::Garage;
use super::room::{self, Room};
use crate::battle_mode::Lineup;
use crate::flow::{Flow, FlowScoped};
use crate::geometry_lod::SourceDetail;
use crate::kind::livery::WornPaint;
use crate::kind::look::WITH_ITS_SCENE;
use crate::kind::{Kind, KindId, Look, Looks};
use crate::render_policy::VisualScope;
use crate::spec::Feed;
use crate::tank::loading::ShellSupply;
use crate::tank_slot::Slot;
use crate::tank_viewer::{Carried, Viewed};
use crate::track::resting::RestingBelts;
use crate::track::rig_geom::RigGeom;
use crate::track::side::Side;

/// The root of the tank that stands in the Garage.
#[derive(Component)]
pub(crate) struct OnStand;

/// The picked tank stands there with its shells aboard. Whoever picks one in `Update` does so before this, or
/// the shells of the next go aboard the last.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct SetDown;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(settle)
        .add_systems(Startup, admit)
        .add_systems(
            Update,
            (
                set_down,
                load.run_if(resource_changed::<Garage>.or_else(any_match_filter::<Added<OnStand>>)),
            )
                .chain()
                .in_set(SetDown)
                .run_if(in_state(Flow::Lobby)),
        );
}

/// Set the picked tank down in place of another, in the paint picked for it. Every look is made
/// before the start screen shows, since the warm-up draws them all, so the scene lands in this frame
/// and no frame shows the stand empty.
pub(super) fn set_down(
    garage: Res<Garage>,
    looks: Res<Looks>,
    places: Res<Places>,
    standing: Query<(Entity, &Kind, &WornPaint), With<OnStand>>,
    mut commands: Commands,
) {
    let picked = garage.tank();
    for (tank, kind, worn) in &standing {
        if kind.id() == picked.id() {
            if *worn != garage.paint() {
                commands.entity(tank).insert(garage.paint());
            }
            return;
        }
        commands.entity(tank).despawn();
    }
    commands.spawn((
        Name::new("Garage tank"),
        OnStand,
        Viewed,
        FlowScoped(Flow::Lobby),
        picked.share(),
        garage.paint(),
        looks.view(picked),
        VisualScope::GARAGE_SOLID,
        SourceDetail,
        places.of(picked).stands,
        Visibility::default(),
    ));
}

/// Put the shells picked for the tank aboard it, as it would go into battle with them.
fn load(garage: Res<Garage>, standing: Query<Entity, With<OnStand>>, mut commands: Commands) {
    let Feed::Shells { racks, .. } = &garage.tank().sheet().main_gun().feed else {
        return; // A gun fed from belts has no shells to pick.
    };
    for tank in &standing {
        let aboard = ShellSupply::stowed(racks, garage.shells().counts());
        commands.entity(tank).insert(Carried(aboard));
    }
}

/// As its scene lands: hide what only stands in for a part, and hang its belts.
fn settle(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    stands: Query<(&Kind, Option<(&Look, &Slot)>), With<OnStand>>,
    names: Query<&Name>,
    mut belts: RestingBelts,
    mut commands: Commands,
) {
    let Ok((kind, shown)) = stands.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let (look, slot) = shown.expect(WITH_ITS_SCENE);
    let landed: Vec<Entity> = scenes.iter_instance_entities(ready.instance_id).collect();
    for &node in &landed {
        let proxy = (names.get(node)).is_ok_and(|name| crate::tank::proxy_of(kind, name).is_some());
        if proxy {
            commands.entity(node).insert(Visibility::Hidden);
        }
    }
    belts.hang(ready.entity, &landed, kind, look, slot);
}

/// Where each tank of the lineup stands, by [`Kind::id`].
#[derive(Resource)]
pub(super) struct Places(HashMap<KindId, Place>);

struct Place {
    stands: Transform,
    /// The box round the tank there, in its own axes: half its size, and its middle.
    half: Vec3,
    middle: Vec3,
}

impl Places {
    fn of(&self, kind: &Kind) -> &Place {
        (self.0.get(kind.id())).expect("a garage holds a tank of the lineup")
    }

    /// `point`, or the place nearest to it in the box round `kind` on the stand.
    pub(super) fn nearest(&self, kind: &Kind, point: Vec3) -> Vec3 {
        let place = self.of(kind);
        let turned = place.stands.rotation;
        let off = turned.inverse() * (point - place.middle);
        let held = off.clamp(-place.half, place.half);
        if held == off {
            point
        } else {
            place.middle + turned * held
        }
    }
}

/// Give each tank of the lineup its place, or refuse one the stand cannot take.
fn admit(lineup: Res<Lineup>, mut commands: Commands) {
    let room = room::get();
    let place = |kind: &Kind| {
        let reach = Reach::of(kind);
        let (half_length, half_width) = (reach.half_length, reach.half_width);
        if let Some(corner) = room.corner_outside(half_length, half_length, half_width) {
            panic!(
                "{}: stands by the middle of its length and reaches {half_length:.2} m each way from \
                 there, {half_width:.2} m to each side: {corner:.2} of the plan is outside baked.hall \
                 in {}; move the tank's place",
                kind.file(),
                room::FILE
            );
        }
        for (field, reach, free) in reach.against(room) {
            assert!(
                reach <= free,
                "{}: reaches {reach:.2} m where {field} in {} leaves {free:.2} m; make room for it \
                 in the Garage",
                kind.file(),
                room::FILE
            );
        }
        let turned = room.stand.turned();
        let rest = kind.running_gear().geometry().hull_rest_y;
        // The hull's origin stands off the place by as much as the middle of the tank does off it.
        let hull = room.over(rest) - turned * (Vec3::NEG_Z * reach.middle);
        let stands = Transform::from_translation(hull).with_rotation(turned);
        let lowest = room.view().lowest.0.0;
        let place = Place {
            stands,
            half: Vec3::new(half_width, (reach.height - lowest) / 2.0, half_length),
            middle: room.over((reach.height + lowest) / 2.0),
        };
        (kind.id().clone(), place)
    };
    commands.insert_resource(Places(lineup.kinds().map(place).collect()));
}

/// How far a tank reaches, metres: its height from the floor, its width from the hull's origin and
/// its length from its own middle, muzzle to stern, by which it stands.
struct Reach {
    /// How far before the hull's origin that middle lies.
    middle: f32,
    half_length: f32,
    half_width: f32,
    /// Before the middle, the gun aside.
    ahead: f32,
    height: f32,
}

impl Reach {
    /// By the tank's armour and its running gear, the gun and what turns with it apart.
    fn of(kind: &Kind) -> Self {
        let geometry = kind.body().geometry();
        let gear = kind.running_gear().geometry();
        let gunner = (kind.sheet().gunner.as_ref())
            .expect("`Kind::build` admits only a tank with a gunner's yaw and pitch");
        let gun = geometry.by_name[&gunner.pitch];

        let (mut half_width, mut height) = (0.0_f32, 0.0_f32);
        // From the hull's origin.
        let (mut muzzle, mut nose, mut stern) = (0.0_f32, 0.0_f32, 0.0_f32);
        for &index in &geometry.ballistic_volumes {
            let node = &geometry.nodes[index];
            let on_gun = std::iter::successors(Some(index), |&node| geometry.nodes[node].parent)
                .any(|node| node == gun);
            for &point in node.primitives.iter().flat_map(|part| &part.positions) {
                let point = node.root_rotation * (node.root_scale * Vec3::from(point));
                let point = node.root_position + point;
                half_width = half_width.max(point.x.abs());
                height = height.max(point.y + gear.hull_rest_y);
                stern = stern.max(point.z);
                let before = if on_gun { &mut muzzle } else { &mut nose };
                *before = before.max(-point.z);
            }
        }
        let belts = Belts::round(gear);
        half_width = half_width.max(belts.half_width);
        (nose, stern) = (nose.max(belts.nose), stern.max(belts.stern));
        let front = muzzle.max(nose);
        let middle = (front - stern) / 2.0;
        Self {
            middle,
            half_length: (front + stern) / 2.0,
            half_width,
            ahead: nose - middle,
            height,
        }
    }

    /// Each reach beside the room the stand has for it.
    fn against(&self, room: &Room) -> [(&'static str, f32, f32); 3] {
        let stand = &room.stand;
        [
            ("stand.half_width", self.half_width, stand.half_width.0.0),
            ("stand.ahead", self.ahead, stand.ahead.0.0),
            ("stand.height", self.height, stand.height.0.0),
        ]
    }
}

/// How far a tank's belts reach from its hull's origin, metres.
pub(super) struct Belts {
    pub(super) half_width: f32,
    pub(super) nose: f32,
    pub(super) stern: f32,
}

impl Belts {
    pub(super) fn round(gear: &RigGeom) -> Self {
        let (mut half_width, mut nose, mut stern) = (0.0_f32, 0.0_f32, 0.0_f32);
        for side in Side::ALL {
            let shoe = gear.link_center_x(side).abs() + gear.model.width / 2.0;
            half_width = half_width.max(shoe);
            let circles = gear.rest.get(side);
            for (axle, radius) in [circles.sprocket(), circles.idler()] {
                let rim = radius + gear.model.pin_to_outer;
                nose = nose.max(rim - axle.x);
                stern = stern.max(rim + axle.x);
            }
        }
        Self {
            half_width,
            nose,
            stern,
        }
    }
}
