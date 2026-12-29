//! The game's damage-model view, game state only.
//!
//! The struck tank's stage view ([`StageView`]), which the corner draws: the view glb of the kind
//! the record names, placed so the hull node sits at the origin (the record's frame), with what only
//! stands in for a part hidden and the tank as it stood in the record ([`Stance`]): every servo the
//! tank file declares posed as the sim poses it ([`servo_pose`] of the node's authored rotation),
//! every recoiling barrel as far back, and every breech block shut or open.

use std::collections::HashMap;

use bevy::prelude::*;

use super::{Corner, CornerRig, Exhibits};
use crate::damage_cam::Stance;
use crate::damage_cam::shapes::shell_meshes;
use crate::geometry_lod::SourceDetail;
use crate::kind::{Kind, Looks};
use crate::render_policy::VisualScope;
use crate::shooting::{BACK, BreechBlock};
use crate::spec::{TankSpec, VolumeSpec};
use crate::tank::{ServoRole, proxy_of, servo_pose};

/// The hull node every tank view names; the record's frame is its frame.
pub(super) const HULL_NODE: &str = "Hull";

/// A mesh of a tank view, classified once: the names of its node and its ancestors up to the
/// view's root, and the material it was authored with.
#[derive(Component)]
pub struct ViewMesh {
    pub names: Vec<String>,
    pub original: Handle<StandardMaterial>,
    pub tier: Tier,
}

/// What a mesh of a tank view is, by the tank's own data: the tank file's volume entry for its
/// nearest declared node says what the volume is (main armour, external armour or a component),
/// and a mesh under no declared node is drawing only, whatever material it wears.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tier {
    /// A declared main-armour volume.
    Armour,
    /// A declared external volume: skirts, wheels, tracks.
    External,
    /// A declared volume with component facets.
    Component,
    /// Not a declared volume, or wearing no substance: drawing only.
    Detail,
}

impl Tier {
    /// The tier of a mesh wearing material `material` (its datablock name) under the node chain
    /// `chain`, nearest first, of a tank whose volume entries are `volumes`.
    pub fn of(
        material: Option<&str>,
        chain: &[String],
        volumes: &HashMap<String, VolumeSpec>,
    ) -> Self {
        let substance = material.is_some_and(|name| {
            crate::substances::SubstanceRegistry::shipped_static()
                .matter_of(name)
                .is_some()
        });
        if !substance {
            return Self::Detail;
        }
        match chain.iter().find_map(|name| volumes.get(name)) {
            None => Self::Detail,
            Some(VolumeSpec::MainArmour) => Self::Armour,
            Some(VolumeSpec::External) => Self::External,
            Some(VolumeSpec::Component(_) | VolumeSpec::PartOf(_)) => Self::Component,
        }
    }
}

/// A shell of the view's tank, in its place: drawn where the record on show names it
/// ([`super::stage::rebuild`]).
#[derive(Component)]
pub struct StowedMesh;

/// A shell's own material, where a frame draws the tank in its own.
pub(super) fn shell_material() -> StandardMaterial {
    StandardMaterial::from(super::timeline::STATE_UNTOUCHED)
}

/// A mesh that only stands in for a part ([`proxy_of`]): never drawn.
#[derive(Component)]
pub struct Proxy;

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
/// origin (the record's frame), drawn by the stage's cameras alone
/// ([`VisualScope::PEN_CAM_STAGE`]) and at source detail ([`SourceDetail`]): a band derived from the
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
                looks.view(&kind),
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

    /// The stage view of the [`fixture`](crate::kind::fixture) kind at `root`, for tests that stand
    /// a scene in for the glb.
    #[cfg(test)]
    pub(super) fn standing_in(root: Entity) -> Self {
        Self {
            kind: crate::kind::fixture().share(),
            root,
            joints: Joints::default(),
            hull: None,
        }
    }

    /// Whether the view is placed: its scene spawned, classified and moved into the record's
    /// frame.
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

/// What the mesh `entity` of a tank of `kind` is: the names of its node chain up to the tank's root
/// (where `is_root` holds), nearest first; its tier, wearing the material named `material` (its
/// datablock name); and whether it only stands in for a part ([`proxy_of`]). The one classification
/// of a tank's mesh, for a view's ([`classify`]) and the live tank's alike.
pub(super) fn chain_and_tier(
    entity: Entity,
    material: Option<&str>,
    kind: &Kind,
    parents: &Query<&ChildOf>,
    is_root: impl Fn(Entity) -> bool,
    names: &Query<&Name>,
) -> (Vec<String>, Tier, bool) {
    let mut chain = Vec::new();
    for node in std::iter::once(entity).chain(parents.iter_ancestors(entity)) {
        if is_root(node) {
            break;
        }
        if let Ok(name) = names.get(node) {
            chain.push(name.as_str().to_owned());
            // More of a component is drawn as that component.
            if let Some(VolumeSpec::PartOf(whole)) = kind.sheet().volumes.get(name.as_str()) {
                chain.push(whole.clone());
            }
        }
    }
    let proxy = chain.iter().any(|name| proxy_of(kind, name).is_some());
    let tier = Tier::of(material, &chain, &kind.sheet().volumes);
    (chain, tier, proxy)
}

/// What the view mesh `entity` of a tank of `kind` is: the names of its node chain up to the view's
/// root (where `is_root` holds), nearest first, its authored material `original` named `material`,
/// and its tier; and whether it only stands in for a part.
fn classify(
    entity: Entity,
    original: Handle<StandardMaterial>,
    material: Option<&str>,
    kind: &Kind,
    parents: &Query<&ChildOf>,
    is_root: impl Fn(Entity) -> bool,
    names: &Query<&Name>,
) -> (ViewMesh, bool) {
    let (chain, tier, proxy) = chain_and_tier(entity, material, kind, parents, is_root, names);
    (
        ViewMesh {
            names: chain,
            original,
            tier,
        },
        proxy,
    )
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

/// Place the stage view once its scene has spawned: every mesh under its root classified at once,
/// since a scene spawns whole, its shells put in their places and the root placed. Idle once
/// placed.
pub fn prepare_stage(
    mut commands: Commands,
    mut view: ResMut<StageView>,
    meshes: Query<
        (
            &MeshMaterial3d<StandardMaterial>,
            Option<&bevy::gltf::GltfMaterialName>,
        ),
        (With<Mesh3d>, Without<ViewMesh>),
    >,
    (parents, children, names): (Query<&ChildOf>, Query<&Children>, Query<&Name>),
    mut transforms: Query<&mut Transform>,
    mut drawn: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if view.placed() {
        return;
    }
    let (root, kind) = (view.root, view.kind.share());
    let spec = kind.sheet();
    let Some((hull, joints)) = place(
        root,
        kind.file(),
        spec,
        &children,
        &names,
        &parents,
        &mut transforms,
    ) else {
        return;
    };
    for entity in children.iter_descendants(root) {
        let Ok((material, material_name)) = meshes.get(entity) else {
            continue;
        };
        let (mesh, proxy) = classify(
            entity,
            material.0.clone(),
            material_name.map(|name| name.0.as_str()),
            &kind,
            &parents,
            |node| node == root,
            &names,
        );
        let mut entity_commands = commands.entity(entity);
        entity_commands.insert(mesh);
        if proxy {
            entity_commands.insert((Proxy, Visibility::Hidden));
        }
    }
    let nodes: HashMap<&str, Entity> = (children.iter_descendants(root))
        .filter_map(|node| Some((names.get(node).ok()?.as_str(), node)))
        .collect();
    let original = materials.add(shell_material());
    for (shell, mesh) in shell_meshes(kind.body().stowed()) {
        let node = nodes.get(&*shell.on).unwrap_or_else(|| {
            panic!(
                "the game's damage-model view: {} racks are on {:?}, which has no view node; \
                 rebuild the certified artifacts",
                kind.file(),
                shell.on
            )
        });
        commands.spawn((
            StowedMesh,
            ViewMesh {
                names: vec![shell.name.clone()],
                original: original.clone(),
                tier: Tier::Component,
            },
            Mesh3d(drawn.add(mesh)),
            Transform::IDENTITY,
            Visibility::Hidden,
            VisualScope::PEN_CAM_STAGE,
            ChildOf(*node),
        ));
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
    use bevy::ecs::system::RunSystemOnce;

    /// What the sheet says only stands in for a part is not a part to look at, whether for a
    /// collision, for a compartment's air or for a shadow: drawn, a barrel would show the plain tube
    /// inside it that casts its shadow. The hull node, of the same tank, is one.
    #[test]
    fn a_mesh_that_stands_in_for_a_part_is_no_part_to_look_at() {
        for kind in crate::kind::shipped_kinds() {
            let sheet = kind.sheet();
            let colliders = sheet.colliders.iter().map(|collider| &collider.node);
            let stand_ins = (colliders.chain(sheet.compartments.keys()))
                .chain(&sheet.shadow_proxies)
                .map(|node| (&**node, true));
            for (name, stands_in) in stand_ins.chain([(HULL_NODE, false)]) {
                let mut world = World::new();
                let root = world.spawn_empty().id();
                let node = (world.spawn((Name::new(name.to_owned()), ChildOf(root)))).id();
                let mesh = world.spawn(ChildOf(node)).id();
                let share = kind.share();
                let (_, _, proxy) = world
                    .run_system_once(move |parents: Query<&ChildOf>, names: Query<&Name>| {
                        chain_and_tier(mesh, None, &share, &parents, |node| node == root, &names)
                    })
                    .unwrap();
                assert_eq!(proxy, stands_in, "{}: {name}", kind.id());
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
