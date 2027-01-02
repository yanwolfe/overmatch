//! What lies inside a tank: `<tank>.inside.glb`, which only this viewer draws, and `<tank>.inside.ron`,
//! which says what of the tank's own model it draws better and which shell lies where. A shell, in a rack or in
//! the gun, is drawn as its round's own model ([`BodyModel::rack`]).
//!
//! Both are held against the tank as the game starts ([`Inside::read`]). The drawing itself is asked for as
//! the player first opens the tank, and with it the models of the shells it carries; they are read off the main
//! thread and let go with the last tank on view, and until they are there an opened tank is empty. Its nodes hang
//! from the tank's own by name, so what a joint carries inside moves with what it carries outside, and its meshes
//! are one for each part, joint and material. A picture that is no tank on view reads the file for itself
//! ([`Painting`]).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::f32::consts::FRAC_PI_2;

use bevy::gltf::{Gltf, GltfMaterial, GltfMaterialName, GltfMesh, GltfNode};
use bevy::math::Affine3A;
use bevy::mesh::PrimitiveTopology;
use bevy::pbr::gltf::standard_material_from_gltf_material;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use serde::Deserialize;

use super::damage::{Block, Models};
use super::landing::Landing;
use super::moving::{InGun, Moving, MovingFile};
use super::stowage::{self, Place, Run};
use super::{Carried, Drawn, Landed, Opening, Thing, Viewed, When, look, spots};
use crate::assets::{lone_material, require_file, required_loaded};
use crate::battle_mode::Lineup;
use crate::geometry_lod::certificate::TrioMember;
use crate::kind::livery::WornPaint;
use crate::kind::words::{Layer, Spot};
use crate::kind::{Kind, folder_file};
use crate::render_policy::VisualScope;
use crate::rounds::{BodyModel, RoundRegistry};
use crate::spec::{Feed, ShellPlace};
use crate::tank::proxy_of;
use crate::track::link_view::view_document;
use crate::warm_up;

/// The shells lie in their places.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Stowed;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, read)
        .add_observer(show_specimens)
        .add_observer(make_room)
        .add_systems(
            SpawnScene,
            (
                let_go.run_if(not(any_with_component::<Viewed>)),
                (hang, paint, stow)
                    .chain()
                    .run_if(any_with_component::<Viewed>),
            )
                .in_set(Stowed),
        );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InsideFile {
    /// Nodes of the tank's own model.
    replaced: BTreeSet<String>,
    /// For each group of the sheet, in the order its places fill, the kinds the drawings show there.
    places: Vec<Vec<Run>>,
    moving: MovingFile,
}

/// What a tank's inside is, whatever its year.
pub(super) struct Inside {
    /// The drawing's path under the asset root.
    glb: String,
    replaced: BTreeSet<String>,
    /// By the sheet's numbers.
    places: Vec<Place>,
    /// How far behind its muzzle the base of the shell in the gun stands; `None` for a gun without a breech
    /// block to rest it against.
    seat: Option<f32>,
    pub(super) moving: Moving,
}

/// The insides of the lineup's tanks, by folder.
#[derive(Resource)]
pub(crate) struct Insides {
    of: HashMap<String, Inside>,
    /// The tank last on view.
    tank: Option<String>,
    loads: Option<Loads>,
}

/// What an opened tank is drawn from. Each file is asked for whole: two labels asked of one not loaded yet
/// decode it twice.
struct Loads {
    drawing: Handle<Gltf>,
    /// The racks' models of the shells it carries.
    shells: Vec<Handle<Gltf>>,
}

/// A kind of shell as its round's own model draws it, by its place in the sheet's stowage.
type Shell = (Mesh3d, MeshMaterial3d<StandardMaterial>);

impl Loads {
    fn ask(server: &AssetServer, drawing: &str, kind: &Kind) -> Self {
        Self {
            drawing: server.load(drawing.to_owned()),
            shells: shells(kind).map(|model| server.load(model.rack)).collect(),
        }
    }

    fn are_there(&self, server: &AssetServer) -> bool {
        std::iter::once(&self.drawing)
            .chain(&self.shells)
            .all(|glb| {
                let path = server
                    .get_path(glb)
                    .expect("each was asked for by its path");
                required_loaded(server, &path.to_string(), glb)
            })
    }
}

/// The shell `model` draws in a rack, of its loaded file.
fn shell(server: &AssetServer, model: &BodyModel) -> Shell {
    let mesh = GltfAssetLabel::Primitive {
        mesh: 0,
        primitive: 0,
    };
    (
        Mesh3d(server.load(mesh.from_asset(model.rack))),
        MeshMaterial3d(lone_material(server, model.rack)),
    )
}

/// The models of the shells `kind` carries, in the sheet's order.
fn shells(kind: &Kind) -> impl Iterator<Item = &'static BodyModel> {
    (kind.sheet().main_gun().stowage().iter()).map(|stowed| {
        (RoundRegistry::shipped().body_model(&stowed.round))
            .expect("the sheet's gate resolves every stowed round")
            .expect("the gun registry refuses a tank gun's round without a body")
    })
}

impl Insides {
    pub(super) fn of(&self, kind: &Kind) -> &Inside {
        (self.of.get(&kind.id().tank)).expect("a tank on view is of the lineup")
    }

    /// The inside of `kind` for a picture that is no tank on view.
    pub(crate) fn painting(&self, kind: &Kind) -> Painting {
        let Inside { glb, replaced, .. } = self.of(kind);
        Painting {
            glb: glb.clone(),
            replaced: replaced.clone(),
        }
    }

    /// The tank on view is `kind`; whether that is another tank than the last.
    pub(super) fn turn_to(&mut self, kind: &Kind) -> bool {
        let another = self.tank.as_ref() != Some(&kind.id().tank);
        if another {
            self.tank = Some(kind.id().tank.clone());
            self.loads = None;
        }
        another
    }
}

/// A tank's inside as it is painted, which whoever draws it reads for itself.
pub(crate) struct Painting {
    glb: String,
    replaced: BTreeSet<String>,
}

/// One mesh of a [`Painting`] where it stands in the tank, in the frame of the tank's own nodes.
pub(crate) struct PaintedPiece {
    pub(crate) node: String,
    pub(crate) places: Vec<Vec3>,
    pub(crate) normals: Vec<Vec3>,
    /// Linear.
    pub(crate) colours: Vec<Vec3>,
    pub(crate) triangles: Vec<u32>,
}

impl Painting {
    /// Of a shipped tank, which nothing of its own model makes way for.
    #[cfg(test)]
    pub(crate) fn shipped(kind: &Kind) -> Self {
        Self {
            glb: folder_file(&kind.id().tank, ".inside.glb"),
            replaced: default(),
        }
    }

    /// Whether it draws the `node` of the tank's own model better.
    pub(crate) fn replaces(&self, node: &str) -> bool {
        self.replaced.contains(node)
    }

    /// Every mesh of it, of all the tank's years, in a tank whose own nodes stand as `own` has them and that wears this
    /// `coat`. It reads the whole file: for a task, not for a frame.
    pub(crate) fn pieces(
        &self,
        own: impl Fn(&str) -> Option<Affine3A>,
        coat: Vec3,
    ) -> Vec<PaintedPiece> {
        const MET: &str = "`Inside::read` met every mesh with its places, normals and colours";
        let file = require_file(
            &crate::assets::asset_root(),
            &self.glb,
            "tank_viewer::Painting",
        );
        let glb =
            gltf::Gltf::from_slice(&file).unwrap_or_else(|fault| panic!("{}: {fault}", self.glb));
        let data = (glb.blob.as_deref()).expect("a glb has its data in it");
        let roots = glb.document.scenes().flat_map(|scene| scene.nodes());
        let mut open: Vec<_> = roots.map(|node| (node, Affine3A::IDENTITY)).collect();
        let mut pieces = Vec::new();
        while let Some((node, parent)) = open.pop() {
            let name = node.name().unwrap_or_default();
            let under = Mat4::from_cols_array_2d(&node.transform().matrix());
            let stands = own(name).unwrap_or_else(|| parent * Affine3A::from_mat4(under));
            open.extend(node.children().map(|child| (child, stands)));
            for mesh in node.mesh().iter().flat_map(|mesh| mesh.primitives()) {
                let material = mesh.material();
                let [red, green, blue, _] = material.pbr_metallic_roughness().base_color_factor();
                let paint = if material.name() == Some(COAT) {
                    coat
                } else {
                    Vec3::new(red, green, blue)
                };
                let read = mesh.reader(|_| Some(data));
                let places = read.read_positions().expect(MET);
                let normals = read.read_normals().expect(MET);
                let colours = read.read_colors(0).expect(MET).into_rgb_f32();
                let places: Vec<Vec3> = places
                    .map(|at| stands.transform_point3(at.into()))
                    .collect();
                let triangles = match read.read_indices() {
                    Some(corners) => corners.into_u32().collect(),
                    None => (0..places.len() as u32).collect(),
                };
                pieces.push(PaintedPiece {
                    node: name.to_owned(),
                    places,
                    normals: normals
                        .map(|out| stands.transform_vector3(out.into()).normalize_or_zero())
                        .collect(),
                    colours: colours.map(|colour| paint * Vec3::from(colour)).collect(),
                    triangles,
                });
            }
        }
        pieces
    }
}

pub(crate) fn read(lineup: Res<Lineup>, mut commands: Commands) {
    let of = |years: &[Kind]| (years[0].id().tank.clone(), Inside::read(years));
    commands.insert_resource(Insides {
        of: lineup.tanks().map(of).collect(),
        tank: None,
        loads: None,
    });
}

/// The names of the nodes of `document` that draw something, without the nodes of `lacks` and all under them.
fn drawn<'a>(document: &'a gltf::Document, lacks: &BTreeSet<String>) -> HashSet<&'a str> {
    let scenes = document.scenes().flat_map(|scene| scene.nodes());
    let (mut open, mut drawn): (Vec<gltf::Node>, _) = (scenes.collect(), HashSet::new());
    while let Some(node) = open.pop() {
        let name = node.name().unwrap_or_default();
        if lacks.contains(name) {
            continue;
        }
        if node.mesh().is_some() {
            drawn.insert(name);
        }
        open.extend(node.children());
    }
    drawn
}

/// Where the nodes of `document` stand, by name.
pub(super) fn places(document: &gltf::Document) -> HashMap<&str, Mat4> {
    let roots = document.scenes().flat_map(|scene| scene.nodes());
    let mut open: Vec<_> = roots.map(|node| (node, Mat4::IDENTITY)).collect();
    let mut places = HashMap::new();
    while let Some((node, parent)) = open.pop() {
        let place = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        open.extend(node.children().map(|child| (child, place)));
        places.insert(node.name().unwrap_or_default(), place);
    }
    places
}

/// A node that `model` and its `inside` both have, and not at one place.
fn astray<'a>(model: &gltf::Document, inside: &'a gltf::Document) -> Option<&'a str> {
    /// Resolution: a millimetre, and one for each metre from the node; the export rounds to a hundredth.
    const APART: f32 = 0.001;
    let model = places(model);
    let at_one_place = |(node, place): &(&str, Mat4)| {
        (model.get(node)).is_none_or(|own| own.abs_diff_eq(*place, APART))
    };
    (places(inside).into_iter()).find_map(|node| (!at_one_place(&node)).then_some(node.0))
}

/// How far behind the muzzle of `kind`'s gun the front of its shut breech block stands, as `drawing` has it.
fn seat(
    kind: &Kind,
    model: &gltf::Document,
    drawing: &gltf::Document,
) -> Result<Option<f32>, String> {
    let gun = kind.sheet().main_gun();
    let Some(block) = gun.block() else {
        return Ok(None);
    };
    let to_muzzle = places(model)[&*gun.muzzle].inverse();
    let stands = places(drawing);
    let is_block = |node: &gltf::Node| node.name() == Some(&*block.node);
    let mut open: Vec<_> = drawing.nodes().filter(is_block).collect();
    let mut front = f32::INFINITY;
    while let Some(node) = open.pop() {
        open.extend(node.children());
        let place = to_muzzle * stands[node.name().unwrap_or_default()];
        for piece in node.mesh().iter().flat_map(|mesh| mesh.primitives()) {
            let bounds = piece.bounding_box();
            for corner in 0..8_usize {
                let end = |axis: usize| [bounds.min, bounds.max][corner >> axis & 1][axis];
                let corner = Vec3::from_array(std::array::from_fn(end));
                front = front.min(place.transform_point3(corner).z);
            }
        }
    }
    if front.is_finite() {
        Ok(Some(front))
    } else {
        Err(format!(
            "the drawing has nothing of the breech block {:?}",
            block.node
        ))
    }
}

/// Whether the warm-up has drawn what `primitive` is drawn with ([`show_specimens`]).
fn is_warmed(primitive: &gltf::Primitive) -> bool {
    use gltf::Semantic::{Colors, Normals, Positions};
    let attributes: Vec<_> = primitive
        .attributes()
        .map(|(semantic, _)| semantic)
        .collect();
    let material = primitive.material();
    [Positions, Normals, Colors(0)]
        .iter()
        .all(|semantic| attributes.contains(semantic))
        && attributes.len() == 3
        && material.alpha_mode() == gltf::material::AlphaMode::Opaque
        && !material.double_sided()
}

impl Inside {
    pub(super) fn replaces(&self, node: &str) -> bool {
        self.replaced.contains(node)
    }

    /// Read a tank's inside, or stop the game on one that does not fit it in one of its `years`: a drawn
    /// node without words, words for a node that is not drawn, a shell or a place that is not there, a joint
    /// that stands elsewhere.
    fn read(years: &[Kind]) -> Self {
        let tank = &years[0].id().tank;
        let [glb, file] = [".inside.glb", ".inside.ron"].map(|suffix| folder_file(tank, suffix));
        let refuse = |why: String| -> ! { panic!("{file}: {why}") };
        let text = require_file(&crate::assets::asset_root(), &file, "tank_viewer::Inside");
        let written: InsideFile =
            ron::de::from_bytes(&text).unwrap_or_else(|fault| refuse(fault.to_string()));

        let model = view_document(&folder_file(tank, TrioMember::View.suffix()));
        let document = view_document(&glb);
        if let Some(node) = astray(&model, &document) {
            refuse(format!(
                "{glb} was made for another model: {node:?} stands elsewhere in the tank's own"
            ));
        }
        let (mut outside, inside) = (drawn(&model, &default()), drawn(&document, &default()));
        outside.retain(|node| years.iter().all(|kind| proxy_of(kind, node).is_none()));
        if let Some(node) = (written.replaced.iter()).find(|&node| !outside.contains(&**node)) {
            refuse(format!("replaced: the tank's model draws no {node:?}"));
        }
        let mut primitives = document.meshes().flat_map(|mesh| mesh.primitives());
        if !primitives.all(|primitive| is_warmed(&primitive)) {
            refuse(format!(
                "{glb}: a mesh has other vertices than place, normal and colour, or an open material"
            ));
        }
        let mut names = HashSet::new();
        let mut materials = document.materials().map(|material| material.name());
        if !materials.all(|name| name.is_some_and(|name| names.insert(name))) {
            refuse(format!("{glb}: every material needs a name of its own"));
        }
        if !names.contains(COAT) {
            refuse(format!("{glb} has no material {COAT:?}"));
        }
        let (mut told, mut stowed) = (HashSet::new(), HashSet::new());
        let rows = &look::get().panel.layers;
        for kind in years {
            let (year, sheet, spots) = (kind.id().year, kind.sheet(), spots(kind));
            for part in spots.values().map(|spot| kind.words().part(&spot.part)) {
                let has_row = |layer: &Layer| rows.iter().any(|(row, _)| row == layer);
                if let Some(layer) = part.layers.iter().find(|&layer| !has_row(layer)) {
                    refuse(format!(
                        "{:?} is in {layer:?}, a layer without a row in assets/ui/tank_viewer.ron",
                        part.name
                    ));
                }
            }
            told.extend(spots.keys().map(|&node| node.to_owned()));
            let apart: HashSet<&str> = sheet.own_material_nodes().collect();
            let wordless = (drawn(&model, &kind.parts().lacks).into_iter())
                .filter(|&node| outside.contains(node) && !apart.contains(node))
                .filter(|&node| !written.replaced.contains(node))
                .chain(sheet.track.shoes.iter().map(|shoe| &*shoe.node))
                .find(|node| !spots.contains_key(node));
            if let Some(node) = wordless {
                refuse(format!("{node:?} is drawn, and has no words in {year}"));
            }
            for (model, shell) in shells(kind).zip(sheet.main_gun().stowage()) {
                let document = view_document(model.rack);
                let pieces = document.meshes().map(|mesh| mesh.primitives().len());
                let is_moved = |place| place != Mat4::IDENTITY;
                if pieces.sum::<usize>() != 1 || places(&document).into_values().any(is_moved) {
                    refuse(format!(
                        "{}: a shell is one mesh in one material, unmoved",
                        model.rack
                    ));
                }
                if !spots.contains_key(&*shell.round) {
                    refuse(format!(
                        "{:?} is stowed, and has no words in {year}",
                        shell.round
                    ));
                }
                stowed.insert(&*shell.round);
            }
        }
        if let Some(shell) = inside.intersection(&stowed).next() {
            refuse(format!(
                "{glb} draws the shell {shell:?}, which has a model of its own"
            ));
        }
        if let Some(node) = inside.iter().find(|&&node| !told.contains(node)) {
            refuse(format!("{glb} draws {node:?}, which has no words"));
        }
        let is_drawn = |node: &&String| {
            [&outside, &inside, &stowed]
                .iter()
                .any(|of| of.contains(&***node))
        };
        if let Some(node) = told.iter().find(|node| !is_drawn(node)) {
            refuse(format!("{node:?} has words, and neither model draws it"));
        }
        // One text for all the years, as the words are: so is what a tank carries.
        let places = match &years[0].sheet().main_gun().feed {
            Feed::Shells { stowage, racks, .. } => {
                stowage::room(&written.places, stowage, racks).unwrap_or_else(|fault| refuse(fault))
            }
            Feed::Belts { .. } => Vec::new(),
        };
        let nodes: HashSet<&str> = model.nodes().filter_map(|node| node.name()).collect();
        let mut carriers = (racks(&years[0]).iter()).map(|place| &*place.on);
        if let Some(node) = carriers.find(|node| !nodes.contains(node)) {
            refuse(format!(
                "the sheet's racks are on {node:?}, which the tank's model has not"
            ));
        }
        let seat = seat(&years[0], &model, &document).unwrap_or_else(|fault| refuse(fault));
        let moving =
            Moving::read(written.moving, &model, &document).unwrap_or_else(|fault| refuse(fault));
        Self {
            glb,
            replaced: written.replaced,
            places,
            seat,
            moving,
        }
    }
}

/// Where a shell can lie in `kind`, by the sheet's numbers.
fn racks(kind: &Kind) -> &[ShellPlace] {
    kind.sheet().racks().map_or(&[], |(_, places)| places)
}

/// With no tank on view its drawing is let go, and the next one opens whole.
fn let_go(mut insides: ResMut<Insides>) {
    if insides.tank.is_some() {
        (insides.tank, insides.loads) = (None, None);
    }
}

/// A mesh of the drawing and what it is drawn in. The name is what the section knows its cut face by: glass has
/// the name of the game's own.
type Dressed = (Mesh3d, MeshMaterial3d<StandardMaterial>, GltfMaterialName);

/// The material of a drawing that stands for the coat of paint its tank wears: weld beads, screws and what
/// else the tank's own model draws otherwise.
const COAT: &str = "Inside_Coat";

/// On the root whose inside hangs in it.
#[derive(Component)]
pub(super) struct Hung {
    shells: Vec<Shell>,
    /// What [`COAT`] is drawn in.
    coat: Handle<StandardMaterial>,
}

/// Where a shell can lie, from its base along X.
#[derive(Component)]
enum Room {
    /// The one of this number of [`Inside`]'s places.
    Rack(usize),
    /// Loaded.
    Gun,
}

/// On a [`Room`] a shell lies in.
#[derive(Component, PartialEq, Clone, Copy)]
struct Holds {
    kind: usize,
    /// Its drawing is there, not its body alone.
    is_drawn: bool,
}

/// The kind of shell the entity a [`Thing`] names holds, and where it lies.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Racks<'w, 's> {
    insides: Res<'w, Insides>,
    rooms: Query<'w, 's, (&'static Room, &'static Holds)>,
}

impl Racks<'_, '_> {
    /// The kind of the shell in `place` and the group it lies in, each by its place in the sheet's list; no
    /// group for the one in the gun.
    pub(super) fn shell(&self, kind: &Kind, place: Entity) -> Option<(usize, Option<usize>)> {
        let (room, holds) = self.rooms.get(place).ok()?;
        Some((holds.kind, self.group(kind, room)))
    }

    fn group(&self, kind: &Kind, room: &Room) -> Option<usize> {
        match room {
            Room::Rack(nth) => Some(self.insides.of(kind).places[*nth].group),
            Room::Gun => None,
        }
    }

    /// How many shells lie in `group`.
    pub(super) fn lying(&self, kind: &Kind, group: usize) -> usize {
        (self.rooms.iter())
            .filter(|(room, _)| self.group(kind, room) == Some(group))
            .count()
    }
}

/// Where a drawing is loaded from, and its loaded assets.
#[derive(bevy::ecs::system::SystemParam)]
struct Drawing<'w> {
    server: Res<'w, AssetServer>,
    glbs: Res<'w, Assets<Gltf>>,
    nodes: Res<'w, Assets<GltfNode>>,
    meshes: Res<'w, Assets<GltfMesh>>,
    materials: Res<'w, Assets<GltfMaterial>>,
    standard: ResMut<'w, Assets<StandardMaterial>>,
}

const LOADED: &str = "a loaded file's assets are in their stores";

/// Room for each shell in a tank that lands.
fn make_room(
    ready: On<WorldInstanceReady>,
    landing: Landing,
    tanks: Query<&Kind, With<Viewed>>,
    insides: Res<Insides>,
    mut commands: Commands,
) {
    let Ok(kind) = tanks.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let nodes = landing.nodes(ready.instance_id);
    for (nth, place) in racks(kind).iter().enumerate() {
        let carrier = ChildOf(nodes[&*place.on]);
        commands.spawn((
            Room::Rack(nth),
            place.stands,
            Visibility::default(),
            carrier,
        ));
    }
    if let Some(behind) = insides.of(kind).seat {
        // A muzzle looks along -Z.
        let seat = Transform::from_xyz(0.0, 0.0, behind);
        let seat = InGun(seat.with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
        let carrier = ChildOf(nodes[&*kind.sheet().main_gun().muzzle]);
        commands.spawn((Room::Gun, seat, Visibility::default(), carrier));
    }
}

/// Hang the inside in the tank on view, once both have landed; ask for it at the player's first look.
fn hang(
    tanks: Query<(Entity, &Kind), (With<Viewed>, With<Landed>, Without<Hung>)>,
    opening: Res<Opening>,
    mut insides: ResMut<Insides>,
    mut drawing: Drawing,
    children: Query<&Children>,
    // A mesh may share its node's name, and one the section has cut has put its own by.
    joints: Query<&Name, (Without<Mesh3d>, Without<Drawn>)>,
    mut commands: Commands,
) {
    for (root, kind) in &tanks {
        if insides.loads.is_none() {
            if !opening.is_open() {
                continue;
            }
            insides.loads = Some(Loads::ask(&drawing.server, &insides.of(kind).glb, kind));
        }
        let loads = insides.loads.as_ref().expect("asked for above");
        if !loads.are_there(&drawing.server) {
            continue;
        }
        let joints = (children.iter_descendants(root))
            .filter_map(|node| Some((joints.get(node).ok()?.to_string(), node)))
            .collect();
        let glb = drawing.glbs.get(&loads.drawing).expect(LOADED);
        let mut graft = Graft {
            joints,
            spots: spots(kind),
            inside: insides.of(kind),
            nodes: &drawing.nodes,
            meshes: &drawing.meshes,
            materials: &drawing.materials,
            standard: &mut drawing.standard,
            made: HashMap::new(),
            names: (glb.named_materials.iter())
                .map(|(name, material)| (material.id(), name.trim_start_matches("Inside_")))
                .collect(),
        };
        let below: HashSet<AssetId<GltfNode>> = (glb.nodes.iter())
            .flat_map(|node| &graft.nodes.get(node).expect(LOADED).children)
            .map(Handle::id)
            .collect();
        for node in glb.nodes.iter().filter(|node| !below.contains(&node.id())) {
            let node = graft.nodes.get(node).expect(LOADED);
            graft.hang(node, root, &mut commands);
        }
        let hung = Hung {
            shells: (shells(kind))
                .map(|model| shell(&drawing.server, model))
                .collect(),
            coat: graft.worn(&glb.named_materials[COAT]),
        };
        commands.entity(root).insert(hung);
    }
}

/// Give the coat the paint its tank wears, without the pattern: nothing it covers is wide enough to show one.
fn paint(
    tanks: Query<(&Kind, &WornPaint, &Hung), Or<(Changed<WornPaint>, Added<Hung>)>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (kind, &worn, hung) in &tanks {
        let paint = kind
            .livery()
            .paint(worn)
            .expect("the Garage picks from the list");
        let mut coat = materials.get_mut(&hung.coat).expect("it is held here");
        coat.base_color = LinearRgba::from_vec3(paint.coat.truncate()).into();
        coat.perceptual_roughness = paint.coat.w;
    }
}

struct Graft<'a> {
    /// The tank's own nodes, by name.
    joints: HashMap<String, Entity>,
    spots: HashMap<&'a str, Spot>,
    inside: &'a Inside,
    nodes: &'a Assets<GltfNode>,
    meshes: &'a Assets<GltfMesh>,
    materials: &'a Assets<GltfMaterial>,
    standard: &'a mut Assets<StandardMaterial>,
    made: HashMap<AssetId<GltfMaterial>, Handle<StandardMaterial>>,
    names: HashMap<AssetId<GltfMaterial>, &'a str>,
}

impl Graft<'_> {
    /// Hang `node` and all below it from `parent`. One the tank has too is the tank's.
    fn hang(&mut self, node: &GltfNode, parent: Entity, commands: &mut Commands) {
        let entity = self.joints.get(&node.name).copied().unwrap_or_else(|| {
            let hung = (
                Name::new(node.name.clone()),
                node.transform,
                Visibility::default(),
                ChildOf(parent),
            );
            commands.spawn(hung).id()
        });
        let moving = &self.inside.moving;
        if let Some(joint) = moving.joint(&node.name, node.transform) {
            commands.entity(entity).insert(joint);
        }
        for (rider, stands) in moving.rides(&node.name) {
            // One of another year is not there.
            if let Some(&rider) = self.joints.get(rider) {
                commands.entity(rider).insert((*stands, ChildOf(entity)));
            }
        }
        if node.mesh.is_some() {
            // A node of another year has words there alone, and nothing of it hangs in this one.
            let Some(spot) = self.spots.get(&*node.name).cloned() else {
                return;
            };
            for dressed in self.dressed(node) {
                let of = Thing::from(spot.clone());
                commands.spawn((dressed, under(entity, of, When::Opened)));
            }
        }
        for child in &node.children {
            let child = self.nodes.get(child).expect(LOADED);
            self.hang(child, entity, commands);
        }
    }

    fn dressed(&mut self, node: &GltfNode) -> Vec<Dressed> {
        let mesh = node.mesh.as_ref().expect("`Inside::read` met it drawn");
        let mesh = self.meshes.get(mesh).expect(LOADED);
        let mut dressed = Vec::new();
        for primitive in &mesh.primitives {
            let worn =
                (primitive.material.as_ref()).expect("a drawing's meshes name their material");
            dressed.push((
                Mesh3d(primitive.mesh.clone()),
                MeshMaterial3d(self.worn(worn)),
                GltfMaterialName(self.names[&worn.id()].to_owned()),
            ));
        }
        dressed
    }

    /// What `material` of the drawing is drawn in, one for all that wear it.
    fn worn(&mut self, material: &Handle<GltfMaterial>) -> Handle<StandardMaterial> {
        let made = self.made.entry(material.id()).or_insert_with(|| {
            let material = self.materials.get(material).expect(LOADED);
            self.standard
                .add(standard_material_from_gltf_material(material))
        });
        made.clone()
    }
}

/// What a mesh under `parent` has beside it, out of sight until `super::show` comes to it.
fn under(parent: Entity, of: Thing, when: When) -> impl Bundle {
    let of = Some(of);
    (Drawn { of, when }, Visibility::Hidden, ChildOf(parent))
}

/// The shells aboard have changed, or the drawing they are drawn from has come.
type Restowed = Or<(Changed<Carried>, Added<Landed>, Added<Hung>)>;

/// Lay the shells aboard in their places: each the body a round meets, and as it is drawn once the inside is there.
fn stow(
    tanks: Query<(&Kind, &Carried, Option<&Hung>), (With<Landed>, Restowed)>,
    (insides, models): (Res<Insides>, Res<Models>),
    rooms: Query<(Entity, &Room, Option<&Holds>)>,
    mut commands: Commands,
) {
    for (kind, carried, hung) in &tanks {
        let lies = stowage::lie(&insides.of(kind).places, &carried.0);
        let (spots, stowage) = (spots(kind), kind.sheet().main_gun().stowage());
        for (place, room, holds) in &rooms {
            let is_drawn = hung.is_some();
            let lies = match *room {
                Room::Rack(nth) => lies[nth],
                Room::Gun => carried.0.chambered().map(usize::from),
            };
            let holding = lies.map(|kind| Holds { kind, is_drawn });
            if holds.copied() == holding {
                continue;
            }
            let mut there = commands.entity(place);
            there.despawn_children().remove::<Holds>();
            let Some(holding) = holding else {
                continue;
            };
            there.insert(holding);
            let of = Thing {
                shell: Some(place),
                ..Thing::from(spots[&*stowage[holding.kind].round].clone())
            };
            let mut turned = 0.0;
            if let Room::Rack(nth) = *room {
                let met = under(place, of.clone(), When::Met(Block::Shell));
                commands.spawn((models.body(kind, nth), met));
                turned = look::get().racks.turned_degrees.0 * nth as f32;
            }
            if let Some(hung) = hung {
                commands.spawn((
                    hung.shells[holding.kind].clone(),
                    under(place, of, When::Opened),
                    Transform::from_rotation(Quat::from_rotation_x(turned.to_radians())),
                ));
            }
        }
    }
}

/// The specimens for the warm-up: one of the one layout and the one kind of material every drawing of an inside
/// has, so that none is loaded for it, and the rounds as they fly, whose other models are laid out and dressed alike.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    warm_up::show(
        &mut commands,
        group,
        &meshes.add(layout()),
        &materials.add(StandardMaterial::default()),
    );
    for round in glbs.flying_rounds(&meshes) {
        warm_up::show(&mut commands, group, &round.mesh, &round.material);
    }
}

/// One triangle as a drawing of an inside lays its vertices out.
pub(super) fn layout() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![Vec3::X, Vec3::Y, Vec3::Z])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![Vec3::Y; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![Vec4::ONE; 3])
        .with_inserted_indices(bevy::mesh::Indices::U32(vec![0, 1, 2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An inside made for an older model is refused: its joints would carry it beside the ones the player
    /// sees. Fixtures. Mutants: a node's place under its parent alone, a turned joint taken for the same.
    #[test]
    fn an_inside_made_for_another_model_is_refused() {
        let file = |hull: &str, gun: &str| {
            let nodes =
                format!(r#"[{{"name":"Hull","children":[1],{hull}}},{{"name":"Gun",{gun}}}]"#);
            let json = format!(
                r#"{{"asset":{{"version":"2.0"}},"scenes":[{{"nodes":[0]}}],"nodes":{nodes}}}"#
            );
            gltf::Gltf::from_slice(json.as_bytes()).unwrap().document
        };
        let at = |x: f32| format!(r#""translation":[{x},0,0]"#);
        let model = file(&at(1.0), &at(2.0));
        assert_eq!(astray(&model, &file(&at(1.0), &at(2.0001))), None);
        assert_eq!(astray(&model, &file(&at(1.0), &at(2.033))), Some("Gun"));
        assert!(astray(&model, &file(&at(1.033), &at(2.0))).is_some());
        let turned = at(2.0) + r#","rotation":[0,0,0.1,0.994987]"#;
        assert_eq!(astray(&model, &file(&at(1.0), &turned)), Some("Gun"));
    }

    /// A tank's weld beads and screws are of its own colour, whichever paint the player steps to: in another they
    /// draw a seam along every plate of an opened tank. Mutants: the first paint for every pick, a coat given once.
    #[test]
    fn what_stands_for_the_coat_wears_the_tank_s_paint() {
        let kind = crate::kind::shipped_kinds()
            .find(|kind| kind.livery().paints().len() > 1)
            .expect("the fixture needs a tank of two paints");
        let mut world = World::new();
        world.init_resource::<Assets<StandardMaterial>>();
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let coat = materials.add(StandardMaterial::default());
        let hung = Hung {
            shells: Vec::new(),
            coat: coat.clone(),
        };
        let tank = world.spawn((kind.share(), hung)).id();
        let paint = world.register_system(paint);
        for worn in [1, 0].map(WornPaint) {
            world.entity_mut(tank).insert(worn);
            world.run_system(paint).expect("it needs no more");
            let of_the_list = kind.livery().paint(worn).expect("one of two");
            let materials = world.resource::<Assets<StandardMaterial>>();
            let drawn = materials.get(&coat).expect("it is held");
            let drawn = drawn.base_color.to_linear().to_vec3();
            assert_eq!(drawn, of_the_list.coat.truncate(), "{}", of_the_list.name);
        }
    }
}
