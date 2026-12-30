//! What lies inside a tank: `<tank>.inside.glb`, which only this viewer draws, and `<tank>.inside.ron`,
//! which says what of the tank's own model it draws better and which shell lies where.
//!
//! Both are held against the tank as the game starts ([`Inside::read`]). The drawing itself is asked for as
//! the player first opens the tank, read off the main thread and let go with the last tank on view; until it
//! is there an opened tank is empty. Its nodes hang from the tank's own by name, so what a joint carries
//! inside moves with what it carries outside, and its meshes are one for each part, joint and material.

use std::collections::{BTreeSet, HashMap, HashSet};

use bevy::gltf::{Gltf, GltfMaterial, GltfMaterialName, GltfMesh, GltfNode};
use bevy::mesh::PrimitiveTopology;
use bevy::pbr::gltf::standard_material_from_gltf_material;
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;
use serde::Deserialize;

use super::damage::{Block, Models};
use super::landing::Landing;
use super::moving::{Moving, MovingFile};
use super::stowage::{self, Place, Run};
use super::{Carried, Drawn, Landed, Opening, Thing, Viewed, When, look, spots};
use crate::assets::{require_file, required_loaded};
use crate::battle_mode::Lineup;
use crate::geometry_lod::certificate::TrioMember;
use crate::kind::livery::WornPaint;
use crate::kind::words::{Layer, Spot};
use crate::kind::{Kind, folder_file};
use crate::render_policy::VisualScope;
use crate::spec::{Feed, ShellPlace};
use crate::tank::proxy_of;
use crate::track::link_view::view_document;
use crate::warm_up;

/// The shells lie in their places.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Stowed;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, read)
        .add_observer(show_specimen)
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
    pub(super) moving: Moving,
}

/// The insides of the lineup's tanks, by folder.
#[derive(Resource)]
pub(super) struct Insides {
    of: HashMap<String, Inside>,
    /// The tank last on view.
    tank: Option<String>,
    drawing: Option<Handle<Gltf>>,
}

impl Insides {
    pub(super) fn of(&self, kind: &Kind) -> &Inside {
        (self.of.get(&kind.id().tank)).expect("a tank on view is of the lineup")
    }

    /// The tank on view is `kind`; whether that is another tank than the last.
    pub(super) fn turn_to(&mut self, kind: &Kind) -> bool {
        let another = self.tank.as_ref() != Some(&kind.id().tank);
        if another {
            self.tank = Some(kind.id().tank.clone());
            self.drawing = None;
        }
        another
    }
}

fn read(lineup: Res<Lineup>, mut commands: Commands) {
    let of = |years: &[Kind]| (years[0].id().tank.clone(), Inside::read(years));
    commands.insert_resource(Insides {
        of: lineup.tanks().map(of).collect(),
        tank: None,
        drawing: None,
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

/// Whether the warm-up has drawn what `primitive` is drawn with ([`show_specimen`]).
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
        let mut told = HashSet::new();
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
            if let Some(shell) =
                (sheet.main_gun().stowage().iter()).find(|stowed| !inside.contains(&*stowed.round))
            {
                refuse(format!("{glb} draws no shell {:?}", shell.round));
            }
        }
        if let Some(node) = inside.iter().find(|&&node| !told.contains(node)) {
            refuse(format!("{glb} draws {node:?}, which has no words"));
        }
        let is_drawn = |node: &&String| outside.contains(&***node) || inside.contains(&***node);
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
        let moving =
            Moving::read(written.moving, &model, &document).unwrap_or_else(|fault| refuse(fault));
        Self {
            glb,
            replaced: written.replaced,
            places,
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
        (insides.tank, insides.drawing) = (None, None);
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
    /// Each kind of shell, by its place in the sheet's stowage.
    shells: Vec<Vec<Dressed>>,
    /// What [`COAT`] is drawn in.
    coat: Handle<StandardMaterial>,
}

/// Where a shell can lie, from its base along X: which of [`Inside`]'s places it is.
#[derive(Component)]
struct Room(usize);

/// On a [`Room`] a shell lies in.
#[derive(Component, PartialEq, Clone, Copy)]
struct Holds {
    kind: usize,
    /// Its drawing is there, not its body alone.
    is_drawn: bool,
}

/// The kind of shell the entity a [`Thing`] names holds, and the group it lies in.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Racks<'w, 's> {
    insides: Res<'w, Insides>,
    rooms: Query<'w, 's, (&'static Room, &'static Holds)>,
}

impl Racks<'_, '_> {
    /// The kind of the shell in `place` and the group it lies in, each by its place in the sheet's list.
    pub(super) fn shell(&self, kind: &Kind, place: Entity) -> Option<(usize, usize)> {
        let (room, holds) = self.rooms.get(place).ok()?;
        Some((holds.kind, self.insides.of(kind).places[room.0].group))
    }

    /// How many shells lie in `group`.
    pub(super) fn lying(&self, kind: &Kind, group: usize) -> usize {
        let places = &self.insides.of(kind).places;
        (self.rooms.iter())
            .filter(|(room, _)| places[room.0].group == group)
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
    mut commands: Commands,
) {
    let Ok(kind) = tanks.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let nodes = landing.nodes(ready.instance_id);
    for (nth, place) in racks(kind).iter().enumerate() {
        let carrier = ChildOf(nodes[&*place.on]);
        commands.spawn((Room(nth), place.stands, Visibility::default(), carrier));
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
        if insides.drawing.is_none() && !opening.is_open() {
            continue;
        }
        let glb = insides.of(kind).glb.clone();
        let handle = (insides
            .drawing
            .get_or_insert_with(|| drawing.server.load(&glb)))
        .clone();
        if !required_loaded(&drawing.server, &glb, &handle) {
            continue;
        }
        let joints = (children.iter_descendants(root))
            .filter_map(|node| Some((joints.get(node).ok()?.to_string(), node)))
            .collect();
        let glb = drawing.glbs.get(&handle).expect(LOADED);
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
        let stowage = kind.sheet().main_gun().stowage();
        let shells: Vec<_> = (stowage.iter())
            .map(|stowed| {
                let node = &glb.named_nodes[&*stowed.round];
                let node = graft.nodes.get(node).expect(LOADED);
                graft.dressed(node)
            })
            .collect();
        let below: HashSet<AssetId<GltfNode>> = (glb.nodes.iter())
            .flat_map(|node| &graft.nodes.get(node).expect(LOADED).children)
            .map(Handle::id)
            .collect();
        for node in glb.nodes.iter().filter(|node| !below.contains(&node.id())) {
            let node = graft.nodes.get(node).expect(LOADED);
            if !stowage.iter().any(|stowed| stowed.round == node.name) {
                graft.hang(node, root, &mut commands);
            }
        }
        let coat = graft.worn(&glb.named_materials[COAT]);
        commands.entity(root).insert(Hung { shells, coat });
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
                commands.spawn(lying(dressed, Thing::from(spot.clone()), entity));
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

/// A mesh of the inside under `parent`, out of sight until `super::show` comes to it.
fn lying(dressed: Dressed, of: Thing, parent: Entity) -> impl Bundle {
    (dressed, under(parent, of, When::Opened))
}

fn under(parent: Entity, of: Thing, when: When) -> impl Bundle {
    let of = Some(of);
    (
        Drawn { of, when },
        Transform::IDENTITY,
        Visibility::Hidden,
        ChildOf(parent),
    )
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
            let holding = lies[room.0].map(|kind| Holds { kind, is_drawn });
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
            let met = under(place, of.clone(), When::Met(Block::Shell));
            commands.spawn((models.body(kind, room.0), met));
            for dressed in hung.iter().flat_map(|hung| &hung.shells[holding.kind]) {
                commands.spawn(lying(dressed.clone(), of.clone(), place));
            }
        }
    }
}

/// The specimen for the warm-up, of the one layout and the one kind of material every drawing of an inside
/// has, so that none is loaded for it.
fn show_specimen(
    add: On<Add<warm_up::Rig>>,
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
