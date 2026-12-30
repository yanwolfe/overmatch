//! The game's damage-model view, game state only.
//!
//! The struck tank's stage view ([`StageView`]), which the corner draws: the view glb of the kind
//! the record names, placed so the hull node sits at the origin (the record's frame), with what only
//! stands in for a part hidden and the tank as it stood in the record ([`Stance`]): every servo the
//! tank file declares posed as the sim poses it ([`servo_pose`] of the node's authored rotation),
//! every recoiling barrel as far back, and every breech block shut or open. What the view draws of
//! it, its own model or its damage model, is the stage's ([`super::stage::rebuild`]).

use bevy::prelude::*;

use super::{Corner, CornerRig, Exhibits};
use crate::damage_cam::Stance;
use crate::damage_cam::shapes::HULL_NODE;
use crate::geometry_lod::SourceDetail;
use crate::kind::{Kind, Looks};
use crate::render_policy::VisualScope;
use crate::shooting::{BACK, BreechBlock};
use crate::spec::TankSpec;
use crate::tank::{ServoRole, proxy_of, servo_pose};
use crate::tank_surface::Undressed;

/// One servo node of a view: its name in the tank file, its role and its authored rest rotation.
struct ServoNode {
    entity: Entity,
    name: String,
    role: ServoRole,
    rest: Quat,
}

/// The nodes of a view that a record's [`Stance`] moves.
#[derive(Default)]
struct Joints {
    servos: Vec<ServoNode>,
    /// By name, each with where it stands at battery.
    barrels: Vec<(Entity, String, Vec3)>,
    /// By name, each with where it stands.
    blocks: Vec<(Entity, String, BreechBlock)>,
}

/// The stage's view of the struck tank: its kind's view glb, placed so its hull node sits at the
/// origin (the record's frame), drawn by no camera but the stage's, and by that one where a frame
/// shows the tank as built (`stage::rebuild`), at source detail ([`SourceDetail`]): a band derived from the
/// battlefield's view measures nothing about a tank its own camera frames close.
#[derive(Resource)]
pub struct StageView {
    /// The kind it shows.
    pub(super) kind: Kind,
    pub root: Entity,
    joints: Joints,
    /// The hull node, once placed: its frame is the record's.
    pub hull: Option<Entity>,
}

impl StageView {
    /// Spawn the stage view of a tank of `kind`.
    pub(super) fn spawn(commands: &mut Commands, looks: &Looks, kind: Kind) -> Self {
        let root = commands
            .spawn((
                kind.share(),
                looks.view(&kind),
                Undressed,
                Transform::IDENTITY,
                Visibility::Hidden,
                VisualScope::PEN_CAM_STAGE,
                SourceDetail,
                CornerRig,
            ))
            .id();
        Self {
            kind,
            root,
            joints: Joints::default(),
            hull: None,
        }
    }

    /// The stage view of a tank of `kind` at `root`, `hull` once placed, for tests that stand a scene
    /// in for the glb.
    #[cfg(test)]
    pub(super) fn standing_in(kind: Kind, root: Entity, hull: Option<Entity>) -> Self {
        Self {
            kind,
            root,
            joints: Joints::default(),
            hull,
        }
    }

    /// Whether the view is placed: its scene spawned and moved into the record's frame.
    pub fn placed(&self) -> bool {
        self.hull.is_some()
    }
}

/// The pose of `node` under its ancestor `root`, from local transforms (globals lag a frame).
pub(super) fn pose_under(
    node: Entity,
    root: Entity,
    parents: &Query<&ChildOf>,
    local: impl Fn(Entity) -> Option<Transform>,
) -> Mat4 {
    let mut pose = Mat4::IDENTITY;
    for ancestor in std::iter::once(node).chain(parents.iter_ancestors(node)) {
        if ancestor == root {
            break;
        }
        if let Some(transform) = local(ancestor) {
            pose = transform.to_matrix() * pose;
        }
    }
    pose
}

/// Place the view at `root` once its hull node exists: the root moved so the hull sits at the
/// origin, and every servo, recoiling barrel and breech block the tank file `spec` declares found
/// under it. `None` until the scene has spawned.
fn place(
    root: Entity,
    vehicle: &str,
    spec: &TankSpec,
    children: &Query<&Children>,
    names: &Query<&Name>,
    parents: &Query<&ChildOf>,
    transforms: &mut Query<&mut Transform>,
) -> Option<(Entity, Joints)> {
    let named = |wanted: &str| {
        children
            .iter_descendants(root)
            .find(|node| names.get(*node).is_ok_and(|n| n.as_str() == wanted))
    };
    let hull = named(HULL_NODE)?;
    let hull_pose = pose_under(hull, root, parents, |node| {
        Some(
            *transforms
                .get(node)
                .expect("the game's damage-model view's spawned glTF nodes carry Transform"),
        )
    });
    *transforms
        .get_mut(root)
        .expect("the game's damage-model stage root is spawned with Transform") =
        Transform::from_matrix(hull_pose.inverse());
    let declared = |field: &str, name: &str| {
        let node = named(name).unwrap_or_else(|| {
            panic!("the game's damage-model view: {vehicle} {field}[{name:?}] has no declared view node; export the declared node and rebuild the certified artifacts")
        });
        let rest = transforms.get(node).expect(
            "the game's damage-model view poses every declared node from its spawned Transform",
        );
        (node, rest)
    };
    let mut joints = Joints::default();
    for (name, servo) in &spec.servos {
        let (node, transform) = declared("servos", name);
        joints.servos.push(ServoNode {
            entity: node,
            name: name.clone(),
            role: servo.role(),
            rest: transform.rotation,
        });
    }
    for name in spec.barrels() {
        let (node, battery) = declared("barrels", name);
        (joints.barrels).push((node, name.clone(), battery.translation));
    }
    for block in spec.blocks() {
        let (node, shut) = declared("breech blocks", &block.node);
        let stands = BreechBlock::new(shut.translation, block);
        (joints.blocks).push((node, block.node.clone(), stands));
    }
    Some((hull, joints))
}

/// Stand `joints` as `stance` has them; a servo or barrel it does not name is at rest, which only a
/// synthetic clip asks for (a simulated record names every declared one).
fn pose_joints(joints: &Joints, stance: &Stance, transforms: &mut Query<&mut Transform>) {
    for servo in &joints.servos {
        let angle = (stance.servo_deg)
            .get(&servo.name)
            .copied()
            .unwrap_or(0.0)
            .to_radians();
        if let Ok(mut transform) = transforms.get_mut(servo.entity) {
            let want = servo_pose(servo.role, servo.rest, angle);
            if transform.rotation != want {
                transform.rotation = want;
            }
        }
    }
    let barrels = joints.barrels.iter().map(|(node, name, battery)| {
        let back = stance.recoil_m.get(name).copied().unwrap_or(0.0);
        (node, *battery + BACK * back)
    });
    let blocks = (joints.blocks.iter())
        .map(|(node, name, block)| (node, block.stands(stance.open_blocks.contains(name))));
    for (node, want) in barrels.chain(blocks) {
        if let Ok(mut transform) = transforms.get_mut(*node)
            && transform.translation != want
        {
            transform.translation = want;
        }
    }
}

/// Place the stage view once its scene has spawned, and hide what in it only stands in for a part
/// ([`proxy_of`]). Idle once placed.
pub fn prepare_stage(
    mut commands: Commands,
    mut view: ResMut<StageView>,
    (parents, children, names): (Query<&ChildOf>, Query<&Children>, Query<&Name>),
    mut transforms: Query<&mut Transform>,
) {
    if view.placed() {
        return;
    }
    let (root, kind) = (view.root, view.kind.share());
    let Some((hull, joints)) = place(
        root,
        kind.file(),
        kind.sheet(),
        &children,
        &names,
        &parents,
        &mut transforms,
    ) else {
        return;
    };
    for node in children.iter_descendants(root) {
        if (names.get(node)).is_ok_and(|name| proxy_of(&kind, name).is_some()) {
            commands.entity(node).insert(Visibility::Hidden);
        }
    }
    view.hull = Some(hull);
    view.joints = joints;
}

/// Stand the stage view as the corner's record has the tank, and show the view while the corner
/// shows one.
pub fn pose_stage(
    view: Res<StageView>,
    exhibits: Res<Exhibits>,
    corner: Res<Corner>,
    mut transforms: Query<&mut Transform>,
    mut visibility: Query<&mut Visibility>,
) {
    let exhibit = corner
        .showing
        .and_then(|showing| exhibits.0.get(showing.record));
    if let Some(exhibit) = exhibit {
        pose_joints(&view.joints, &exhibit.stance, &mut transforms);
    }
    if let Ok(mut v) = visibility.get_mut(view.root) {
        v.set_if_neq(if exhibit.is_some() && view.placed() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage::FunctionRole;
    use bevy::ecs::system::RunSystemOnce;

    /// What the sheet says only stands in for a part is not a part to look at, whether for a
    /// collision, for a compartment's air, for a shadow or for what a round meets behind the armour:
    /// drawn, a barrel would show the plain tube inside it that casts its shadow, and an open turret
    /// ring the crew's shapes. The hull node, of the same tank, is one, and so is a gun's barrel.
    #[test]
    fn what_stands_in_for_a_part_is_no_part_to_look_at() {
        for kind in crate::kind::shipped_kinds() {
            let sheet = kind.sheet();
            let colliders = sheet.colliders.iter().map(|collider| &collider.node);
            let is_barrel = |role| {
                use FunctionRole::{BowMgBarrel, CoaxMgBarrel, GunBarrel};
                matches!(role, GunBarrel | CoaxMgBarrel | BowMgBarrel)
            };
            let enclosed = sheet.volumes.keys().filter(|node| {
                let component = sheet.volume_on(node).and_then(|(_, of)| of.component());
                component.is_some_and(|of| match of.function {
                    Some(function) => !is_barrel(function.role),
                    None => of.crew.is_some(),
                })
            });
            let stand_ins: Vec<&str> = (colliders.chain(sheet.compartments.keys()))
                .chain(&sheet.shadow_proxies)
                .chain(enclosed)
                .map(|node| &**node)
                .collect();
            let mut world = World::new();
            let root = world.spawn(Transform::IDENTITY).id();
            let mut node = |name: &str| {
                let node = (Name::new(name.to_owned()), Transform::IDENTITY);
                (world.spawn((node, Visibility::Inherited, ChildOf(root)))).id()
            };
            let nodes = kind.body().geometry().nodes.iter();
            let nodes: Vec<_> = nodes.map(|of| (&*of.name, node(&of.name))).collect();
            world.insert_resource(StageView::standing_in(kind.share(), root, None));
            world.run_system_once(prepare_stage).unwrap();
            for (name, node) in nodes {
                let is_hidden = world.get(node) == Some(&Visibility::Hidden);
                assert_eq!(
                    is_hidden,
                    stand_ins.contains(&name),
                    "{}: {name}",
                    kind.id()
                );
            }
        }
    }

    /// The game's damage-model stage must reject a certified view that lacks a declared servo;
    /// otherwise the recorded path is drawn against an invented rest pose. FIXTURE DATA: one yaw.
    #[test]
    #[should_panic(expected = "servos[\"fixture servo\"] has no declared view node")]
    fn a_spawned_stage_requires_its_declared_servo_node() {
        let mut spec = crate::track::rig_geom::fixture_sheet();
        let servo = crate::tank::ServoSpec::test_continuous(crate::tank::ServoRole::Yaw, 1.0);
        spec.servos = std::collections::HashMap::from([("fixture servo".to_owned(), servo)]);
        let mut world = World::new();
        let root = world.spawn(Transform::IDENTITY).id();
        world.spawn((Name::new(HULL_NODE), Transform::IDENTITY, ChildOf(root)));
        world
            .run_system_once(
                move |children: Query<&Children>,
                      names: Query<&Name>,
                      parents: Query<&ChildOf>,
                      mut transforms: Query<&mut Transform>| {
                    place(
                        root,
                        "fixture.tank.ron",
                        &spec,
                        &children,
                        &names,
                        &parents,
                        &mut transforms,
                    );
                },
            )
            .unwrap();
    }
}
