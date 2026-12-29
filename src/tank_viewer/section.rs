//! The section view: a plane that comes in from one side of the tank and takes away what closes it in, its
//! armour, fittings, running gear and ammunition stowage, every piece of the armour view and all that the damage
//! model view lets the player look through. All else stands whole behind it.

use std::collections::{HashMap, HashSet};

use bevy::camera::primitives::Aabb;
use bevy::gltf::GltfMaterialName;
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;

use super::look;
use super::moving::Joint;
use super::{Drawn, Opening, Viewed, When, inside};
use crate::kind::Kind;
use crate::kind::livery::WornPaint;
use crate::kind::words::Layer;
use crate::render_policy::VisualScope;
use crate::tank_cut::{CutMaterial, Cuts, TankCut};
use crate::tank_surface::TankSurfaceMaterial;
use crate::terrain_shadow::TerrainShadow;
use crate::track::belt_draw::{self, BeltMaterial};
use crate::warm_up;

/// Resolution: so far off the tank the plane stands before it comes in and once it is through, metres, so that
/// no face of the tank lies in it.
const CLEAR: f32 = 0.02;

/// What the section goes through wears its cut copy.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Sectioned;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<CutMaterial>::default())
        .init_resource::<Plane>()
        .add_observer(show_specimens)
        .add_systems(
            SpawnScene,
            lay.in_set(Sectioned).after(inside::Stowed).run_if(opens),
        );
    wearing::<TankSurfaceMaterial>(app);
    wearing::<BeltMaterial>(app);
    wearing::<StandardMaterial>(app);
}

pub(super) fn wearing<M: Cuts>(app: &mut App) {
    app.insert_resource(Copies::<M>(HashMap::new()))
        .add_systems(
            SpawnScene,
            wear::<M>.in_set(Sectioned).after(lay).run_if(opens),
        );
}

/// The player moved the plane or painted the tank, a mesh has come, or the tank has gone and all that was cut
/// of it is let go.
fn opens(
    opening: Res<Opening>,
    landed: Query<(), Added<Drawn>>,
    painted: Query<(), (With<Viewed>, Changed<WornPaint>)>,
    mut gone: RemovedComponents<Viewed>,
) -> bool {
    let gone = gone.read().count() > 0;
    gone || opening.is_changed() || !landed.is_empty() || !painted.is_empty()
}

/// Where the player has the plane.
#[derive(Clone, Copy, Default)]
pub(super) struct Section {
    pub(super) from: Side,
    /// 0 before the tank, 1 behind it.
    pub(super) depth: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Side {
    #[default]
    Left,
    Right,
    Front,
    Rear,
    Top,
}

impl Side {
    pub(super) const ALL: [Self; 5] = [Self::Left, Self::Right, Self::Front, Self::Rear, Self::Top];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Left => "Left",
            Self::Right => "Right",
            Self::Front => "Front",
            Self::Rear => "Rear",
            Self::Top => "Top",
        }
    }

    /// Out of the tank there, in its own frame.
    fn out(self) -> Dir3 {
        match self {
            Self::Left => Dir3::NEG_X,
            Self::Right => Dir3::X,
            Self::Front => Dir3::NEG_Z,
            Self::Rear => Dir3::Z,
            Self::Top => Dir3::Y,
        }
    }
}

/// The plane in the world; `None` while it takes nothing away.
#[derive(Resource, Default, PartialEq)]
pub(super) struct Plane(pub(super) Option<TankCut>);

/// Where a mesh lies along `out`, from its near end to its far one.
fn span(out: Vec3, stands: Affine3A, bounds: &Aabb) -> (f32, f32) {
    let middle = out.dot(stands.transform_point3a(bounds.center).into());
    let half = bounds.relative_radius(&out.into(), &stands.matrix3);
    (middle - half, middle + half)
}

impl Plane {
    /// Whether it leaves anything of a cut mesh.
    pub(super) fn leaves(&self, stands: &GlobalTransform, bounds: &Aabb) -> bool {
        let Some(cut) = self.0 else {
            return true;
        };
        span(cut.plane.truncate(), stands.affine(), bounds).0 < cut.plane.w
    }
}

/// Lay the plane, its way as long as the armour and running gear of the tank's own model reach with everything
/// at rest: what moves does not move the plane. They land measured, the meshes of the inside do not.
fn lay(
    opening: Res<Opening>,
    tanks: Query<(Entity, &Kind), With<Viewed>>,
    drawn: Query<(Entity, &Drawn, &Aabb)>,
    nodes: Query<(&Transform, Option<&Joint>, &ChildOf)>,
    // In the frame a tank lands in no `GlobalTransform` of its is right yet.
    poses: TransformHelper,
    mut plane: ResMut<Plane>,
) {
    let Section { from, depth } = opening.section;
    let Some((root, kind)) = tanks.iter().next().filter(|_| depth > 0.0) else {
        plane.set_if_neq(Plane(None));
        return;
    };
    let tank = poses.compute_global_transform(root);
    let tank = tank.expect("a tank on view stands somewhere");
    let out = tank.rotation() * from.out();
    let at_rest = |mesh: Entity| {
        let (mut node, mut stands) = (mesh, Affine3A::IDENTITY);
        while node != root {
            let (now, joint, parent) = (nodes.get(node)).expect("it hangs in the tank on view");
            let rest = joint.map_or(*now, |joint| joint.rest);
            (node, stands) = (parent.parent(), rest.compute_affine() * stands);
        }
        tank.affine() * stands
    };
    let reach = (drawn.iter())
        .filter(|(_, drawn, _)| {
            let own = matches!(drawn.when, When::Always | When::Closed);
            let part = drawn.part(kind).filter(|_| own);
            part.is_some_and(|part| part.is_in(&[Layer::Armour, Layer::Gear]))
        })
        .map(|(mesh, _, bounds)| span(*out, at_rest(mesh), bounds))
        .reduce(|one, other| (one.0.min(other.0), one.1.max(other.1)));
    let Some((near, far)) = reach else {
        return; // The tank has not landed yet.
    };
    let look = &look::get().section;
    let (across, up) = from.out().any_orthonormal_pair();
    let lines = tank.rotation() * (across + up).normalize() * look.lines_per_metre.0.0;
    plane.set_if_neq(Plane(Some(TankCut {
        plane: out.extend((far + CLEAR).lerp(near - CLEAR, depth)),
        face: look.face(None),
        lines: lines.extend(look.lines_share.0.0),
    })));
}

/// On a mesh the section goes through, while there is one.
#[derive(Component)]
// The mouse finds the inside of a cut plate as it finds its outside.
#[require(RayCastBackfaces)]
pub(super) struct Cut;

/// On a mesh that wears a cut copy: its own material.
#[derive(Component)]
struct Whole<M: Material>(Handle<M>);

/// The cut copy of each material that a cut mesh wears, and its cut face.
#[derive(Resource)]
struct Copies<M: Cuts>(HashMap<AssetId<M>, (Handle<M::Copy>, Vec4)>);

/// Whether a mesh closes the tank in. A shell does not: it lies in what does.
fn closes_in(drawn: &Drawn, kind: &Kind) -> bool {
    match drawn.when {
        When::Bare(_) => return true,
        When::Met(_) => return drawn.is_clear(),
        When::Always | When::Closed | When::Opened => {}
    }
    let closing = [Layer::Armour, Layer::Fittings, Layer::Gear, Layer::Shells];
    let shell = drawn.of.as_ref().and_then(|thing| thing.shell);
    shell.is_none() && drawn.part(kind).is_some_and(|part| part.is_in(&closing))
}

/// Dress what the plane goes through in cut copies, or in its own again.
fn wear<M: Cuts>(
    plane: Res<Plane>,
    tanks: Query<&Kind, With<Viewed>>,
    uncut: Query<
        (
            Entity,
            &Drawn,
            &MeshMaterial3d<M>,
            Option<&GltfMaterialName>,
        ),
        Without<Cut>,
    >,
    cut: Query<(Entity, &Whole<M>)>,
    mut copies: ResMut<Copies<M>>,
    // A copy may be of the very type it is a copy of.
    mut materials: ParamSet<(Res<Assets<M>>, ResMut<Assets<M::Copy>>)>,
    mut commands: Commands,
) {
    let (Some(by), Some(kind)) = (plane.0, tanks.iter().next()) else {
        for (mesh, whole) in &cut {
            (commands.entity(mesh))
                .remove::<(Cut, RayCastBackfaces, Whole<M>, MeshMaterial3d<M::Copy>)>()
                .insert(MeshMaterial3d(whole.0.clone()));
        }
        copies.0.clear();
        return;
    };
    let mut worn: HashSet<_> = cut.iter().map(|(_, whole)| whole.0.id()).collect();
    let closing = (uncut.iter()).filter(|(_, drawn, ..)| closes_in(drawn, kind));
    for (mesh, _, material, name) in closing {
        worn.insert(material.id());
        let (copy, _) = (copies.0.entry(material.id()))
            .or_insert_with(|| {
                let face = look::get().section.face(name.map(|name| &**name));
                (materials.p1().reserve_handle(), face)
            })
            .clone();
        (commands.entity(mesh))
            .remove::<MeshMaterial3d<M>>()
            .insert((Cut, Whole(material.0.clone()), MeshMaterial3d(copy)));
    }
    // What the year before wore goes with it.
    copies.0.retain(|whole, _| worn.contains(whole));
    let wholes = materials.p0();
    let made: Vec<_> = (copies.0.iter())
        .map(|(&whole, &(ref copy, face))| {
            let whole = wholes.get(whole).expect("a mesh that is cut holds its own");
            (copy.id(), whole.cut_by(TankCut { face, ..by }))
        })
        .collect();
    let mut cut = materials.p1();
    for (id, copy) in made {
        cut.insert(id, copy).expect("its handle is held here");
    }
}

/// The specimens for the warm-up: a cut copy of all a tank and its inside are drawn in.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    (standard, terrain): (Res<Assets<StandardMaterial>>, Res<TerrainShadow>),
    (mut meshes, mut buffers): (ResMut<Assets<Mesh>>, ResMut<Assets<ShaderBuffer>>),
    mut plain: ResMut<Assets<CutMaterial>>,
    (mut surfaces, mut belts): (
        ResMut<Assets<TankSurfaceMaterial>>,
        ResMut<Assets<BeltMaterial>>,
    ),
    mut commands: Commands,
) {
    const LOADED: &str = "a loaded glb's materials load with it";
    let by = TankCut::SPECIMEN;
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    let inside = plain.add(StandardMaterial::default().cut_by(by));
    warm_up::show(&mut commands, group, &meshes.add(inside::layout()), &inside);
    for (authored, surface) in glbs.tank_body(&meshes) {
        if let Some(surface) = surface {
            let cut = surfaces.get(&surface).expect(LOADED).cut_by(by);
            warm_up::show(&mut commands, group, &authored.mesh, &surfaces.add(cut));
        } else {
            let cut = standard.get(&authored.material).expect(LOADED).cut_by(by);
            warm_up::show(&mut commands, group, &authored.mesh, &plain.add(cut));
        }
    }
    for (shoe, worn) in glbs.shoes(&meshes) {
        let (belt, table) = belt_draw::specimen(&shoe, &mut buffers);
        let worn = standard.get(&worn).expect(LOADED);
        let cut = belt_draw::belt_material(worn, table, &terrain).cut_by(by);
        warm_up::show(&mut commands, group, &meshes.add(belt), &belts.add(cut));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tank_viewer::{Thing, When, spots};

    /// A player who cuts a tank tells its glass from its steel: a mesh's cut face is its own material's, and
    /// one the look names no face for is steel's. Mutants: one face for all, the face of whichever mesh came
    /// first.
    #[test]
    fn glass_is_cut_as_glass() {
        let kind = crate::kind::fixture();
        let closing = (spots(kind).into_values().map(Thing::from))
            .map(|of| Drawn {
                of: Some(of),
                when: When::Always,
            })
            .find(|drawn| closes_in(drawn, kind))
            .expect("a tank has armour");
        let mut world = World::new();
        world.insert_resource(Plane(Some(TankCut::SPECIMEN)));
        world.insert_resource(Copies::<StandardMaterial>(HashMap::new()));
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<CutMaterial>>();
        world.spawn((Viewed, kind.share()));
        let cut = [Some("RHA"), Some("Glass"), None].map(|name| {
            let mut whole = world.resource_mut::<Assets<StandardMaterial>>();
            let whole = MeshMaterial3d(whole.add(StandardMaterial::default()));
            let of = closing.of.clone();
            let when = closing.when;
            let mut mesh = world.spawn((Drawn { of, when }, whole));
            if let Some(name) = name {
                mesh.insert(GltfMaterialName(name.to_owned()));
            }
            mesh.id()
        });
        let wear = world.register_system(wear::<StandardMaterial>);
        world.run_system(wear).expect("it needs no more");
        let copies = world.resource::<Assets<CutMaterial>>();
        let [steel, glass, nameless] = cut.map(|mesh| {
            let worn = (world.get::<MeshMaterial3d<CutMaterial>>(mesh)).expect("it is cut");
            copies.get(&worn.0).expect("it is held").extension.cut.face
        });
        assert_eq!(steel, nameless);
        assert_ne!(steel, glass);
    }
}
