//! The tank on the Garage's stand: the one the player has picked, as its files draw it. It is no
//! [`Tank`](crate::tank::Tank) and nothing of the simulation knows it: a [`Kind`] in its look, set
//! down on its belts where the room's file says.

use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};

use super::Garage;
use super::room::{self, Stand};
use crate::battle_mode::Lineup;
use crate::flow::{Flow, FlowScoped};
use crate::geometry_lod::SourceDetail;
use crate::kind::{Kind, Look, Looks};
use crate::render_policy::VisualScope;
use crate::track::resting::RestingBelts;
use crate::track::side::Side;

/// The root of the tank that stands in the Garage.
#[derive(Component)]
pub(crate) struct OnStand;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(settle)
        .add_systems(Startup, admit)
        .add_systems(Update, set_down.run_if(in_state(Flow::Lobby)));
}

/// Set the picked tank down in place of another. Every look is made before the start screen shows,
/// since the warm-up draws them all, so the scene lands in this frame and no frame shows the stand
/// empty.
fn set_down(
    garage: Res<Garage>,
    looks: Res<Looks>,
    standing: Query<(Entity, &Kind), With<OnStand>>,
    mut commands: Commands,
) {
    let picked = garage.tank();
    for (tank, kind) in &standing {
        if kind.id() == picked.id() {
            return;
        }
        commands.entity(tank).despawn();
    }
    let rest = picked.running_gear().geometry().hull_rest_y;
    let stand = &room::get().stand;
    commands.spawn((
        Name::new("Garage tank"),
        OnStand,
        FlowScoped(Flow::Lobby),
        picked.share(),
        looks.view(picked),
        VisualScope::GARAGE_SOLID,
        SourceDetail,
        Transform::from_translation(stand.centre.0.0.with_y(rest))
            .with_rotation(Quat::from_rotation_y(stand.faces.0.to_radians())),
        Visibility::default(),
    ));
}

/// As its scene lands: hide what only stands in for a part, and hang its belts.
fn settle(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    stands: Query<(&Kind, &Look), With<OnStand>>,
    names: Query<&Name>,
    mut belts: RestingBelts,
    mut commands: Commands,
) {
    let Ok((kind, look)) = stands.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let landed: Vec<Entity> = scenes.iter_instance_entities(ready.instance_id).collect();
    for &node in &landed {
        let proxy = (names.get(node)).is_ok_and(|name| crate::tank::proxy_of(kind, name).is_some());
        if proxy {
            commands.entity(node).insert(Visibility::Hidden);
        }
    }
    belts.hang(ready.entity, &landed, kind, look);
}

/// Refuse a lineup with a tank the stand cannot take.
fn admit(lineup: Res<Lineup>) {
    let stand = &room::get().stand;
    for kind in lineup.kinds() {
        for (field, reach, free) in Reach::of(kind).against(stand) {
            assert!(
                reach <= free,
                "{}: reaches {reach:.2} m where stand.{field} of {} has {free:.2} m; make room \
                 for it in the Garage",
                kind.file(),
                room::FILE
            );
        }
    }
}

/// How far a tank on the stand reaches from the stand's centre, metres.
#[derive(Default)]
struct Reach {
    half_width: f32,
    ahead: f32,
    astern: f32,
    height: f32,
    gun: f32,
}

impl Reach {
    /// By the tank's armour and its running gear, the gun and what turns with it apart.
    fn of(kind: &Kind) -> Self {
        let geometry = kind.body().geometry();
        let gear = kind.running_gear().geometry();
        let gun = (kind.sheet().gunner_aim()).and_then(|(_, pitch)| geometry.by_name.get(pitch));
        let mut reach = Self::default();
        for &index in &geometry.ballistic_volumes {
            let node = &geometry.nodes[index];
            let on_gun = std::iter::successors(Some(index), |&node| geometry.nodes[node].parent)
                .any(|node| Some(&node) == gun);
            for &point in node.primitives.iter().flat_map(|part| &part.positions) {
                let point = node.root_rotation * (node.root_scale * Vec3::from(point));
                reach.take(node.root_position + point, gear.hull_rest_y, on_gun);
            }
        }
        for side in Side::ALL {
            let shoe = gear.link_center_x(side).abs() + gear.model.width / 2.0;
            reach.half_width = reach.half_width.max(shoe);
            let circles = gear.rest.get(side);
            for (axle, radius) in [circles.sprocket(), circles.idler()] {
                let rim = radius + gear.model.pin_to_outer;
                reach.ahead = reach.ahead.max(rim - axle.x);
                reach.astern = reach.astern.max(rim + axle.x);
            }
        }
        reach
    }

    /// A `point` of the hull's frame, whose origin stands `rest` metres off the floor.
    fn take(&mut self, point: Vec3, rest: f32, on_gun: bool) {
        self.half_width = self.half_width.max(point.x.abs());
        self.astern = self.astern.max(point.z);
        self.height = self.height.max(point.y + rest);
        let before = if on_gun {
            &mut self.gun
        } else {
            &mut self.ahead
        };
        *before = before.max(-point.z);
    }

    /// Each reach beside the room the stand has for it.
    fn against(&self, stand: &Stand) -> [(&'static str, f32, f32); 5] {
        [
            ("half_width", self.half_width, stand.half_width.0),
            ("ahead", self.ahead, stand.ahead.0),
            ("astern", self.astern, stand.astern.0),
            ("height", self.height, stand.height.0),
            ("gun", self.gun, stand.gun.0),
        ]
    }
}
