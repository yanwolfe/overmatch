//! The section view: a plane that comes in from one side of the tank and takes away what closes it in, its
//! armour, fittings, running gear and ammunition stowage, every piece of the armour view and all that the damage
//! model view lets the player look through. All else stands whole behind it.
//!
//! What the plane goes through is cut, not hidden: a body's own mesh is put by ([`Cut`]) and [`Piece`]s of it are
//! drawn in its place, what stays of it ([`cut`]) and the face cut into it ([`face`]). They are its children, so they
//! move, hide and take light as it does.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::{NoAutoAabb, VisibilityClass};
use bevy::ecs::change_detection::Tick;
use bevy::ecs::query::QueryData;
use bevy::gltf::GltfMaterialName;
use bevy::math::Affine3A;
use bevy::mesh::{MeshTag, VertexAttributeValues};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, ComputeTaskPool, Task, block_on};

use super::damage::{Glass, PartLook};
use super::moving::Joint;
use super::{Drawn, Opening, Viewed, When, inside, look};
use crate::kind::Kind;
use crate::kind::words::Layer;
use crate::render_policy::VisualScope;
use crate::tank_surface::TankSurfaceMaterial;
use crate::track::belt_draw::{self, BeltMaterial};
use crate::track::link_view::{BeltFrames, ShoeBelt};
use crate::warm_up;

mod cut;
mod face;

pub(crate) use cut::CutPlane;
use cut::{Face, Stays, Step};
pub(super) use face::Faces;
use face::Worn;

/// Resolution: so far off the tank the plane stands before it comes in and once it is through, metres, so that
/// no face of the tank lies in it.
const CLEAR: f32 = 0.02;

/// What the section goes through is cut.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Sectioned;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Plane>()
        .init_resource::<Cutting>()
        .add_observer(show_specimens)
        .add_systems(
            SpawnScene,
            (
                lay.after(inside::Stowed).run_if(opens),
                // Of what is shown, where it stands now.
                cut_up.after(lay).after(super::show).in_set(Sectioned),
            ),
        );
}

/// What a cut face is drawn in, on view and in a battle.
pub(super) fn faces(app: &mut App) {
    app.add_systems(Startup, face::forge);
}

/// The player moved the plane, a mesh has come, or the tank has gone.
fn opens(
    opening: Res<Opening>,
    landed: Query<(), Added<Drawn>>,
    mut gone: RemovedComponents<Viewed>,
) -> bool {
    let gone = gone.read().count() > 0;
    gone || opening.is_changed() || !landed.is_empty()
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

/// The plane in the world.
#[derive(Resource, Default, PartialEq)]
pub(super) struct Plane {
    /// `None` while it takes nothing away.
    pub(super) by: Option<CutPlane>,
    /// The way across the lines on a cut face, as long as there are lines to a metre.
    lines: Vec3,
}

/// Where a mesh lies along `out`, from its near end to its far one.
fn span(out: Vec3, stands: Affine3A, bounds: &Aabb) -> (f32, f32) {
    let middle = out.dot(stands.transform_point3a(bounds.center).into());
    let half = bounds.relative_radius(&out.into(), &stands.matrix3);
    (middle - half, middle + half)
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
        plane.set_if_neq(Plane::default());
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
    plane.set_if_neq(Plane {
        by: Some(CutPlane {
            out: *out,
            at: (far + CLEAR).lerp(near - CLEAR, depth),
        }),
        lines: tank.rotation() * lines(*from.out()),
    });
}

/// The way across the lines on the face of a cut that looks `out`, as long as there are lines to a metre.
fn lines(out: Vec3) -> Vec3 {
    let (across, up) = out.any_orthonormal_pair();
    (across + up).normalize() * look::get().section.lines_per_metre.0.0
}

/// On a body the plane takes something of, in place of its own mesh.
#[derive(Component)]
pub(super) struct Cut {
    whole: Handle<Mesh>,
    /// What is drawn of it; none of one that is all away.
    pub(super) pieces: Vec<Entity>,
}

/// On what is drawn of a cut body, its child.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Piece {
    Kept,
    /// It hides what is behind it, whatever its body does.
    Face,
}

/// On what another body in its very place shows the cut face of.
#[derive(Component)]
pub(super) struct Faceless;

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

#[derive(QueryData)]
struct Body {
    entity: Entity,
    drawn: &'static Drawn,
    shown: &'static Visibility,
    mesh: AnyOf<(&'static Mesh3d, &'static Cut)>,
    /// None on a mesh of the inside in the frame it lands in.
    bounds: Option<&'static Aabb>,
    matter: Option<&'static GltfMaterialName>,
    belt: Option<(&'static ShoeBelt, Ref<'static, BeltFrames>)>,
    is_painted: Has<MeshMaterial3d<TankSurfaceMaterial>>,
    is_faceless: Has<Faceless>,
}

impl BodyItem<'_, '_> {
    fn whole(&self) -> &Handle<Mesh> {
        match self.mesh {
            (_, Some(cut)) => &cut.whole,
            (Some(mesh), _) => &mesh.0,
            (None, None) => unreachable!("`AnyOf` finds one of the two"),
        }
    }
}

/// How the plane and a body stand to each other, and when a belt's links were last laid.
type Stand = (CutPlane, Affine3A, Option<Tick>);

/// The cutting, which goes on beside the frames: a plane along a belt takes longer than one lasts.
#[derive(Resource, Default)]
pub(super) struct Cutting {
    /// How each body stood in the cut that is shown.
    stood: HashMap<Entity, Stand>,
    /// Each mesh the plane has gone through, where a task can read it.
    whole: HashMap<AssetId<Mesh>, Arc<Mesh>>,
    /// The next cut: all that has moved since the one that is shown.
    next: Option<Task<Vec<(Entity, Stand, Made)>>>,
}

#[cfg(test)]
impl Cutting {
    pub(super) fn is_on(&self) -> bool {
        self.next.is_some()
    }
}

/// What becomes of a body.
enum Made {
    Whole,
    Nothing,
    Part {
        kept: Box<Mesh>,
        face: Option<(Box<Mesh>, Handle<StandardMaterial>)>,
    },
}

/// A body the plane may go through.
struct Job {
    by: CutPlane,
    mesh: Arc<Mesh>,
    stands: Affine3A,
    /// Where each link of a belt lies in the world.
    links: Option<Vec<Affine3A>>,
    is_painted: bool,
    /// How its face is drawn, and [`Plane::lines`].
    face: Option<(Worn, Vec3)>,
}

impl Job {
    fn run(self) -> Made {
        let places = (self.mesh.attribute(Mesh::ATTRIBUTE_POSITION))
            .and_then(VertexAttributeValues::as_float3)
            .expect("a drawn mesh has places");
        let links = match self.mesh.attribute(belt_draw::ATTRIBUTE_RECORD) {
            Some(VertexAttributeValues::Uint32(links)) => &links[..],
            _ => &[],
        };
        let places: Vec<Vec3> = match &self.links {
            None => (places.iter())
                .map(|&at| self.stands.transform_point3(at.into()))
                .collect(),
            Some(stand) => (places.iter().zip(links))
                .map(|(&at, &link)| stand[link as usize].transform_point3(at.into()))
                .collect(),
        };
        let kept = match cut::cut(&self.mesh, &places, self.by) {
            Stays::Whole => return Made::Whole,
            Stays::Nothing => return Made::Nothing,
            Stays::Part(kept) => *kept,
        };
        let face = self.face.and_then(|(worn, lines)| {
            // A belt's shoes are a body each, and their triangles lie shoe after shoe.
            let link = |step: &Step| links.get(step.by as usize);
            let faces: Vec<Face> = (kept.rim.chunk_by(|one, next| link(one) == link(next)))
                .map(|rim| Face::within(rim, self.by))
                .filter(|face| !face.triangles.is_empty())
                .collect();
            // Between two shells of one mesh the plane meets no steel.
            (!faces.is_empty()).then(|| {
                let mesh = face::mesh(&faces, self.by, worn.over, self.stands, lines);
                (Box::new(mesh), worn.material)
            })
        });
        let mut kept = if self.is_painted {
            kept.numbered()
        } else {
            kept.mesh
        };
        if self.links.is_some() {
            // Its vertices lie where no shoe does, and the mouse must not find them there.
            kept.asset_usage = RenderAssetUsages::RENDER_WORLD;
        }
        Made::Part {
            kept: Box::new(kept),
            face,
        }
    }
}

/// Cut what the player sees that closes the tank in, wherever the plane or a body has moved. A cut is put in place whole,
/// and the one before it stays until then, so that no two bodies ever show two depths. Only what the player has not seen
/// cut yet is waited for.
fn cut_up(
    (plane, faces): (Res<Plane>, Res<Faces>),
    tanks: Query<(&Kind, &Visibility), With<Viewed>>,
    bodies: Query<Body>,
    // In the frame a tank lands in no `GlobalTransform` of its is right yet.
    poses: TransformHelper,
    mut cutting: ResMut<Cutting>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let (Some(by), Some((kind, tank))) = (plane.by, tanks.iter().next()) else {
        if plane.is_changed() {
            for body in bodies.iter().filter(|body| body.mesh.1.is_some()) {
                put(&mut commands, &body, Made::Whole, &mut meshes);
            }
            *cutting = Cutting::default();
        }
        return;
    };
    let Cutting { stood, whole, next } = &mut *cutting;
    let is_shown = |body: &BodyItem| match body.shown {
        Visibility::Visible => true,
        Visibility::Hidden => false,
        Visibility::Inherited => *tank != Visibility::Hidden,
    };
    let shown: Vec<_> = (bodies.iter())
        .filter(|body| is_shown(body) && closes_in(body.drawn, kind))
        .collect();
    let there: HashSet<Entity> = shown.iter().map(|body| body.entity).collect();
    stood.retain(|body, _| there.contains(body));
    whole.retain(|mesh, _| meshes.contains(*mesh));
    let is_new = shown.iter().any(|body| !stood.contains_key(&body.entity));
    if is_new {
        *next = None;
    } else if let Some(task) = next.take_if(|task| task.is_finished()) {
        let done = block_on(task);
        put_all(&mut commands, &bodies, done, stood, &mut meshes);
    } else if next.is_some() {
        return;
    }
    let (mut done, mut jobs) = (Vec::new(), Vec::new());
    for body in shown {
        let stands = poses.compute_global_transform(body.entity);
        let stands = stands.expect("it hangs in the tank on view").affine();
        let laid = body.belt.as_ref().map(|(_, frames)| frames.last_changed());
        let stand = (by, stands, laid);
        if stood.get(&body.entity) == Some(&stand) {
            continue;
        }
        let made = match body.bounds.map(|bounds| span(by.out, stands, bounds)) {
            Some((_, far)) if far < by.at => Made::Whole,
            Some((near, _)) if near >= by.at => Made::Nothing,
            _ => {
                let mesh = (whole.entry(body.whole().id())).or_insert_with(|| {
                    Arc::new(match &body.belt {
                        Some((belt, frames)) => belt_draw::readable(belt, frames.count(), &meshes),
                        None => {
                            let mesh = meshes.get(body.whole());
                            mesh.expect("what is drawn is loaded").clone()
                        }
                    })
                });
                let links = body.belt.as_ref().map(|(_, frames)| {
                    let links = 0..frames.count();
                    links.map(|link| stands * frames.pose(link)).collect()
                });
                let worn = || faces.of(body.matter.map(|name| &**name));
                let job = Job {
                    by,
                    mesh: mesh.clone(),
                    stands,
                    links,
                    is_painted: body.is_painted,
                    face: (!body.is_faceless).then(|| (worn(), plane.lines)),
                };
                jobs.push((body.entity, stand, job));
                continue;
            }
        };
        done.push((body.entity, stand, made));
    }
    if done.is_empty() && jobs.is_empty() {
        return;
    }
    if is_new {
        done.extend(ComputeTaskPool::get().scope(|scope| {
            for (body, stand, job) in jobs {
                scope.spawn(async move { (body, stand, job.run()) });
            }
        }));
        put_all(&mut commands, &bodies, done, stood, &mut meshes);
        return;
    }
    let beside = AsyncComputeTaskPool::get();
    let tasks: Vec<_> = (jobs.into_iter())
        .map(|(body, stand, job)| beside.spawn(async move { (body, stand, job.run()) }))
        .collect();
    *next = Some(beside.spawn(async move {
        for task in tasks {
            done.push(task.await);
        }
        done
    }));
}

/// Put a cut that is whole in place of the one before it.
fn put_all(
    commands: &mut Commands,
    bodies: &Query<Body>,
    done: Vec<(Entity, Stand, Made)>,
    stood: &mut HashMap<Entity, Stand>,
    meshes: &mut Assets<Mesh>,
) {
    for (body, stand, made) in done {
        if let Ok(body) = bodies.get(body) {
            stood.insert(body.entity, stand);
            put(commands, &body, made, meshes);
        } // It has gone with its tank.
    }
}

/// Draw what stays of `body` as the body itself is drawn.
fn draw_kept(commands: &mut Commands, body: &BodyItem, kept: Handle<Mesh>) -> Entity {
    let piece = commands.spawn_empty().id();
    let is_belt = body.belt.is_some();
    (commands.entity(body.entity)).clone_with_opt_in(piece, move |own| {
        own.without_required_components(|own| {
            own.allow::<(
                MeshMaterial3d<TankSurfaceMaterial>,
                MeshMaterial3d<BeltMaterial>,
                MeshMaterial3d<StandardMaterial>,
                MeshMaterial3d<Glass>,
                MeshMaterial3d<PartLook>,
                MeshTag,
            )>();
            if is_belt {
                own.allow::<(Aabb, NoAutoAabb)>();
            }
        });
    });
    let hangs = (
        Transform::IDENTITY,
        Visibility::Inherited,
        ChildOf(body.entity),
    );
    (commands.entity(piece)).insert((Name::new("Kept"), Piece::Kept, Mesh3d(kept), hangs));
    piece
}

/// Draw `body` as it was `made`.
fn put(commands: &mut Commands, body: &BodyItem, made: Made, meshes: &mut Assets<Mesh>) {
    if let (_, Some(cut)) = body.mesh {
        for &piece in &cut.pieces {
            commands.entity(piece).despawn();
        }
    }
    let pieces = match made {
        Made::Whole => {
            if let (_, Some(cut)) = body.mesh {
                let mut body = commands.entity(body.entity);
                put_back(body.remove::<Cut>(), cut.whole.clone());
            }
            return;
        }
        Made::Nothing => Vec::new(),
        Made::Part { kept, face } => {
            let kept = draw_kept(commands, body, meshes.add(*kept));
            let face = face.map(|(mesh, worn)| {
                let look = (Mesh3d(meshes.add(*mesh)), MeshMaterial3d(worn));
                let face = (
                    Name::new("Cut face"),
                    Piece::Face,
                    look,
                    ChildOf(body.entity),
                );
                commands.spawn(face).id()
            });
            std::iter::once(kept).chain(face).collect()
        }
    };
    let whole = body.whole().clone();
    take_off(&mut commands.entity(body.entity)).insert(Cut { whole, pieces });
}

/// Take the mesh off `body`, which stays shown as what hangs on it is.
pub(crate) fn take_off<'a, 'b>(body: &'a mut EntityCommands<'b>) -> &'a mut EntityCommands<'b> {
    // A mesh is counted anew in the classes each time it comes.
    body.remove::<(Mesh3d, VisibilityClass)>()
}

/// Put a mesh back on `body`. The render world let go of its material with the mesh, and takes it up again only where
/// `ViewVisibility` has changed.
pub(crate) fn put_back(body: &mut EntityCommands, whole: Handle<Mesh>) {
    body.insert((Mesh3d(whole), ViewVisibility::HIDDEN));
}

/// What `by` leaves of the closed `body` of `material`, which stands in the plane's own frame, and the face cut into it;
/// `None` where it takes all of it.
pub(super) fn through(body: Mesh, material: &str, by: CutPlane) -> Option<(Mesh, Option<Mesh>)> {
    let places = (body.attribute(Mesh::ATTRIBUTE_POSITION))
        .and_then(VertexAttributeValues::as_float3)
        .expect("a drawn mesh has places");
    let places: Vec<Vec3> = places.iter().copied().map(Vec3::from).collect();
    let kept = match cut::cut(&body, &places, by) {
        Stays::Whole => return Some((body, None)),
        Stays::Nothing => return None,
        Stays::Part(kept) => *kept,
    };
    // Between two bodies of one mesh the plane meets no steel.
    let face = (!kept.rim.is_empty()).then(|| Face::within(&kept.rim, by));
    let face = face.filter(|face| !face.triangles.is_empty()).map(|face| {
        let over = face::over(Some(material));
        face::mesh(&[face], by, over, Affine3A::IDENTITY, lines(by.out))
    });
    Some((kept.mesh, face))
}

/// One cut face and what it is drawn in, for the warm-up.
pub(super) fn face_specimen(
    faces: &Faces,
    meshes: &mut Assets<Mesh>,
) -> (Handle<Mesh>, Handle<StandardMaterial>) {
    (meshes.add(face::specimen()), faces.of(None).material)
}

/// The specimens for the warm-up: a cut face, and what stays of each layout a tank's painted meshes have. All else that
/// is cut keeps its layout.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    faces: Res<Faces>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    let (face, material) = face_specimen(&faces, &mut meshes);
    warm_up::show(&mut commands, group, &face, &material);
    for (authored, surface) in glbs.tank_body(&meshes) {
        if let Some(surface) = surface {
            let kept = numbered(&meshes, &authored.mesh);
            let kept = meshes.add(kept);
            warm_up::show(&mut commands, group, &kept, &surface);
        }
    }
}

/// One mesh of each layout that only a section has.
pub(super) fn layouts(glbs: &warm_up::Glbs, meshes: &mut Assets<Mesh>) -> Vec<Handle<Mesh>> {
    let kept = glbs.tank_layouts(meshes).into_iter();
    let kept: Vec<Mesh> = kept.map(|whole| numbered(meshes, &whole)).collect();
    let made = kept.into_iter().chain([face::specimen()]);
    made.map(|mesh| meshes.add(mesh)).collect()
}

/// `whole` with the attribute that [`cut::Kept::numbered`] brings.
fn numbered(meshes: &Assets<Mesh>, whole: &Handle<Mesh>) -> Mesh {
    let whole = meshes
        .get(whole)
        .expect("a loaded glb's meshes load with it");
    let numbers = vec![[0.0_f32; 2]; whole.count_vertices()];
    (whole.clone()).with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, numbers)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player who cuts a tank tells its glass from its steel, by the names the tanks' drawings give their materials;
    /// what has no name there is steel. Mutant: one face for all.
    #[test]
    fn glass_is_cut_as_glass() {
        let mut app = App::new();
        app.add_plugins(AssetPlugin::default())
            .init_asset::<Image>()
            .init_asset::<StandardMaterial>()
            .add_systems(Startup, face::forge);
        app.update();
        let faces = app.world().resource::<Faces>();
        let worn = |name| faces.of(name).material;
        assert_eq!(worn(Some("RHA")), worn(None));
        assert_ne!(worn(Some("RHA")), worn(Some("Glass")));
    }
}
