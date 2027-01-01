//! The damage model view: what a round meets in the tank on view, the game's damage model and game state only.
//! Its armour and running gear are see-through ([`glass`]), and in them stand its components and the shells
//! aboard, each told at the mouse with its HP and what needs it ([`needs`]).
//!
//! A component is a volume of the sheet as the tank's own model draws it; a shell is the body a round meets in
//! its place (`crate::tank::stowed`). A tank on view is whole; one in a battle, or in the picture of a hit, is drawn as it
//! stands ([`live`]), and may be cut ([`cut`]).

use std::collections::{BTreeSet, HashMap};

use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfMaterialName;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use bevy::world_serialization::WorldInstanceReady;

use super::landing::{Landing, VolumeMesh};
use super::section::{self, Faceless, Faces};
use super::{Drawn, Thing, Viewed, When, armour, look};
use crate::bake::MeshGeometry;
use crate::ballistics::box_classes::BoxClasses;
use crate::battle_mode::Lineup;
use crate::damage::Part;
use crate::kind::{Kind, KindId};
use crate::render_policy::VisualScope;
use crate::spec::{ComponentSpec, VolumeSpec};
use crate::tank::loading::Racks;
use crate::track::belt_draw;
use crate::warm_up;

mod cut;
mod glass;
mod live;
mod needs;
mod part;

pub(crate) use cut::CutHull;
pub(crate) use glass::{BeltGlass, Glass};
pub(crate) use live::DrawnAsMet;
pub(crate) use part::{PartLook, Standing};

/// What a piece is to the player, who can take each away by itself.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Block {
    Armour,
    Gear,
    Module,
    Crew,
    Shell,
}

impl Block {
    pub(super) const ALL: [(Self, &str); 5] = [
        (Self::Armour, "Armour"),
        (Self::Gear, "Running gear"),
        (Self::Module, "Modules"),
        (Self::Crew, "Crew"),
        (Self::Shell, "Ammunition"),
    ];

    /// Of the volume `node` of `kind`'s sheet.
    fn of(kind: &Kind, node: &str) -> Self {
        match &kind.sheet().volumes[node] {
            VolumeSpec::Component(component) if component.crew.is_some() => Self::Crew,
            VolumeSpec::Component(_) => Self::Module,
            VolumeSpec::PartOf(whole) => Self::of(kind, whole),
            VolumeSpec::MainArmour | VolumeSpec::External => match armour::Class::of(kind, node) {
                Some(armour::Class::Gear) => Self::Gear,
                _ => Self::Armour,
            },
        }
    }

    /// Whether the player looks through it.
    pub(super) fn is_glass(self) -> bool {
        matches!(self, Self::Armour | Self::Gear)
    }
}

/// What the player reads of a component besides its name.
struct Facts {
    hp: u32,
    /// Empty where nothing needs it.
    needed_for: String,
}

/// A tank's damage model.
struct Model {
    blocks: BTreeSet<Block>,
    /// By its volume's node.
    components: HashMap<String, Facts>,
    /// The body of the shell in each place of its racks, from its base along X.
    shells: Vec<Handle<Mesh>>,
    /// Its tracks as a round meets them (`crate::tank::belt`), in the root's frame.
    tracks: Vec<Handle<Mesh>>,
}

/// The damage model of each tank of the lineup, by [`Kind::id`], and what it is drawn in.
#[derive(Resource)]
pub(super) struct Models {
    of: HashMap<KindId, Model>,
    backing: Handle<Glass>,
    veil: Handle<Glass>,
    glass: Handle<Glass>,
    /// Of what is no steel, by its row in `materials.ron`.
    others: HashMap<&'static str, Handle<Glass>>,
    /// Whole components.
    module: Handle<PartLook>,
    crew: Handle<PartLook>,
    shell: Handle<PartLook>,
}

/// What a piece is drawn in.
enum Worn {
    Backing(Handle<Glass>),
    Veil(Handle<Glass>),
    Glass(Handle<Glass>),
    Component(Handle<PartLook>),
}

impl Models {
    fn of(&self, kind: &Kind) -> &Model {
        (self.of.get(kind.id())).expect("a tank of the lineup is on view")
    }

    /// Whether `kind` has anything of `block`.
    pub(super) fn has(&self, kind: &Kind, block: Block) -> bool {
        self.of(kind).blocks.contains(&block)
    }

    /// What a player reads under the name of the component `node` of `kind`.
    pub(super) fn component(&self, kind: &Kind, node: &str) -> String {
        let Facts { hp, needed_for } = &self.of(kind).components[node];
        if needed_for.is_empty() {
            format!("{hp} HP")
        } else {
            format!("{hp} HP\nRequired for: {needed_for}")
        }
    }

    /// What a player reads under the name of a shell in the group `nth` of `racks`, where `lying` of them lie.
    pub(super) fn shell(&self, racks: &Racks, nth: usize, lying: usize) -> String {
        let (hp, group) = (BoxClasses::shipped().shell_hp(), &racks.groups()[nth]);
        let (places, secs) = (group.places, group.load.secs());
        format!("{hp} HP\nRack: {lying} of {places} shells, load time {secs:.1} s")
    }

    /// The body of the shell in the place `number` of `kind`.
    pub(super) fn body(&self, kind: &Kind, number: usize) -> impl Bundle {
        (
            Name::new("Shell's body"),
            Mesh3d(self.of(kind).shells[number].clone()),
            MeshMaterial3d(self.shell.clone()),
        )
    }

    /// The tracks at rest, as a round meets them, of a tank of `kind` whose root is `root`.
    pub(super) fn tracks(&self, kind: &Kind, root: Entity) -> impl Iterator<Item = VolumeMesh> {
        let strips = kind.body().belts().strips().zip(&self.of(kind).tracks);
        strips.map(move |(strip, mesh)| VolumeMesh {
            on: root,
            carrier: strip.name.to_owned(),
            node: strip.name.to_owned(),
            matter: kind.sheet().track.substance.clone(),
            mesh: Mesh3d(mesh.clone()),
            place: Transform::IDENTITY,
        })
    }

    /// What a component of `block` wears while it is whole.
    fn whole(&self, block: Block) -> &Handle<PartLook> {
        match block {
            Block::Crew => &self.crew,
            Block::Module => &self.module,
            Block::Shell => &self.shell,
            Block::Armour | Block::Gear => unreachable!("armour is glass"),
        }
    }

    /// What armour of `matter` wears: its backing, its veil and its glass.
    fn glasses(&self, matter: &str) -> [&Handle<Glass>; 3] {
        let glass = self.others.get(matter).unwrap_or(&self.glass);
        [&self.backing, &self.veil, glass]
    }

    /// The same over a belt of `matter` that `table` places.
    fn over_belt(
        &self,
        glasses: &Assets<Glass>,
        matter: &str,
        table: &Handle<ShaderBuffer>,
    ) -> [BeltGlass; 3] {
        self.glasses(matter).map(|glass| BeltGlass {
            base: glasses.get(glass).expect("`Models` holds it").clone(),
            extension: glass::Placed {
                table: table.clone(),
            },
        })
    }

    /// Lay a specimen of `mesh` in each glass under `group`, for the warm-up.
    fn show_glass(&self, commands: &mut Commands, group: Entity, mesh: &Handle<Mesh>) {
        for glass in [&self.backing, &self.veil, &self.glass] {
            warm_up::show(commands, group, mesh, glass);
        }
    }

    /// Spawn the pieces that draw `volume` of `block` beside it, `more` on each: of armour its backing, its veil and its
    /// glass, of a component itself, whole.
    fn draw<B: Bundle>(
        &self,
        commands: &mut Commands,
        block: Block,
        volume: &VolumeMesh,
        more: impl Fn() -> B,
    ) -> Vec<Entity> {
        let worn = if block.is_glass() {
            let [backing, veil, glass] = self.glasses(&volume.matter).map(Handle::clone);
            vec![Worn::Backing(backing), Worn::Veil(veil), Worn::Glass(glass)]
        } else {
            vec![Worn::Component(self.whole(block).clone())]
        };
        let mut spawn = |worn: Worn| {
            let mut piece = commands.spawn((
                volume.mesh.clone(),
                GltfMaterialName(volume.matter.clone()),
                volume.place,
                ChildOf(volume.on),
                more(),
            ));
            match worn {
                Worn::Backing(backing) => {
                    piece.insert((Name::new("Backing"), MeshMaterial3d(backing)))
                }
                Worn::Veil(veil) => piece.insert((Name::new("Veil"), MeshMaterial3d(veil))),
                Worn::Glass(glass) => piece.insert((Name::new("Glass"), MeshMaterial3d(glass))),
                Worn::Component(part) => {
                    piece.insert((Name::new("Component"), MeshMaterial3d(part)))
                }
            };
            piece.id()
        };
        worn.into_iter().map(&mut spawn).collect()
    }
}

/// The damage model of each tank of the lineup and what it is drawn in, for the tank on view and for those in a battle.
/// Whoever draws a battle mounts it (`crate::damage_cam::pen_cam::materials`).
pub(crate) fn damage_model(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<Glass>::default(),
        MaterialPlugin::<BeltGlass>::default(),
        MaterialPlugin::<PartLook>::default(),
        section::faces,
        live::plugin,
    ))
    .add_systems(Startup, forge)
    .add_observer(show_specimens);
}

/// The damage model of the tank on view. It needs [`damage_model`].
pub(super) fn plugin(app: &mut App) {
    app.add_observer(lay);
}

fn forge(
    lineup: Res<Lineup>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut glasses: ResMut<Assets<Glass>>,
    mut parts: ResMut<Assets<PartLook>>,
    mut commands: Commands,
) {
    let look = &look::get().damage;
    let of = (lineup.kinds())
        .map(|kind| (kind.id().clone(), model(kind, &mut meshes)))
        .collect();
    let mut whole = |block| parts.add(PartLook::whole(block));
    let others = look.others.iter();
    commands.insert_resource(Models {
        of,
        backing: glasses.add(Glass::backing()),
        veil: glasses.add(Glass::veil()),
        glass: glasses.add(Glass::of(look.armour.0)),
        others: others
            .map(|(name, tint)| (&**name, glasses.add(Glass::of(tint.0))))
            .collect(),
        module: whole(Block::Module),
        crew: whole(Block::Crew),
        shell: whole(Block::Shell),
    });
}

fn model(kind: &Kind, meshes: &mut Assets<Mesh>) -> Model {
    let volumes = &kind.sheet().volumes;
    let components = (volumes.iter()).filter_map(|(node, volume)| {
        let ComponentSpec { hp, crew, function } = *volume.component()?;
        let part = (crew.map(Part::from)).or(function.map(|function| function.role.into()));
        let needed_for = part.map_or_else(String::new, |part| needs::said(kind, part));
        Some((node.clone(), Facts { hp, needed_for }))
    });
    let stowed = kind.body().stowed();
    // Those of one length share a body.
    let mut made: HashMap<*const MeshGeometry, Handle<Mesh>> = HashMap::new();
    let shells = (stowed.shells().iter()).map(|shell| {
        let body = stowed.mesh(shell);
        let mesh = (made.entry(std::ptr::from_ref(body)))
            .or_insert_with(|| meshes.add(faceted(&body.positions, &body.indices)));
        mesh.clone()
    });
    let shells: Vec<_> = shells.collect();
    let tracks = (kind.body().belts().strips())
        .map(|strip| meshes.add(faceted(&strip.mesh.positions, &strip.mesh.indices)));
    let outside = volumes.keys().map(|node| Block::of(kind, node));
    Model {
        blocks: (outside.chain([Block::Gear]))
            .chain((!shells.is_empty()).then_some(Block::Shell))
            .collect(),
        components: components.collect(),
        shells,
        tracks: tracks.collect(),
    }
}

/// A body with an edge between any two faces. Its vertices are those of a tank's inside, white, so that the warm-up
/// has its specimens ([`super::inside::layout`]).
pub(super) fn faceted(positions: &[[f32; 3]], indices: &[u32]) -> Mesh {
    let corners: Vec<_> = indices.iter().map(|&at| positions[at as usize]).collect();
    let all = 0..corners.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![Vec4::ONE; corners.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_computed_flat_normals()
        .with_inserted_indices(Indices::U32(all.collect()))
}

/// Lay each piece of a tank that lands beside its drawing, and its tracks on its root, out of sight until
/// [`super::show`] comes to it.
fn lay(
    ready: On<WorldInstanceReady>,
    landing: Landing,
    tanks: Query<&Kind, With<Viewed>>,
    models: Res<Models>,
    mut commands: Commands,
) {
    let Ok(kind) = tanks.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let volumes = landing.volumes(ready.instance_id, kind).into_iter();
    let volumes = volumes.map(|volume| (Block::of(kind, &volume.node), volume));
    let tracks = models.tracks(kind, ready.entity);
    for (block, volume) in volumes.chain(tracks.map(|track| (Block::Gear, track))) {
        let of = (!block.is_glass()).then(|| {
            let spot = (kind.words().volume(kind.id().year, &volume.node))
                .expect("`Words::fit` refuses a volume without a name");
            Thing {
                volume: Some(volume.node.clone()),
                ..Thing::from(spot)
            }
        });
        let pieces = models.draw(&mut commands, block, &volume, || {
            let (of, when) = (of.clone(), When::Met(block));
            (Drawn { of, when }, Visibility::Hidden)
        });
        if let [backing, veil, glass] = pieces[..] {
            // Light falls on what stands in it.
            for under in [backing, veil] {
                commands.entity(under).insert((VisualScope::GLOW, Faceless));
            }
            commands.entity(glass).insert(VisualScope::GLOW);
        }
    }
}

/// The share of its colour a hit's field keeps once the hit has played.
pub(crate) fn fields_keep() -> f32 {
    look::get().damage.fields_keep.0.0
}

/// For the warm-up of a view of its own, as the picture of a hit is: a damage model, whole and cut.
#[derive(SystemParam)]
pub(crate) struct DamageSpecimens<'w> {
    models: Res<'w, Models>,
    faces: Res<'w, Faces>,
}

impl DamageSpecimens<'_> {
    /// Lay under `group` what a view of tanks whose meshes have the layouts of `tanks` draws of their damage models.
    pub(crate) fn show(
        &self,
        commands: &mut Commands,
        group: Entity,
        tanks: &[Handle<Mesh>],
        meshes: &mut Assets<Mesh>,
    ) {
        let (models, cut) = (&self.models, meshes.add(cut::layout()));
        let faceted = meshes.add(super::inside::layout());
        for mesh in tanks.iter().chain([&faceted, &cut]) {
            models.show_glass(commands, group, mesh);
        }
        for mesh in tanks.iter().chain([&faceted]) {
            warm_up::show(commands, group, mesh, &models.module);
        }
        let (face, material) = section::face_specimen(&self.faces, meshes);
        warm_up::show(commands, group, &face, &material);
    }
}

/// The specimens for the warm-up: the glass and a component over each layout of a tank's meshes and over that of its
/// tracks at rest and its shells, the glass over a belt's too, a component also over what a section leaves of them.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    mut meshes: ResMut<Assets<Mesh>>,
    (models, glasses): (Res<Models>, Res<Assets<Glass>>),
    mut belt_glasses: ResMut<Assets<BeltGlass>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_EFFECT);
    let mut whole = glbs.tank_layouts(&meshes);
    whole.push(meshes.add(super::inside::layout()));
    for mesh in &whole {
        models.show_glass(&mut commands, group, mesh);
    }
    for (shoe, _) in glbs.shoes(&meshes) {
        let (belt, table) = belt_draw::specimen(&shoe, &mut buffers);
        let belt = meshes.add(belt);
        for glass in models.over_belt(&glasses, "", &table) {
            warm_up::show(&mut commands, group, &belt, &belt_glasses.add(glass));
        }
    }
    // On the Garage's stand a component casts.
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_SOLID);
    let cut = section::layouts(&glbs, &mut meshes);
    for mesh in whole.iter().chain(&cut) {
        warm_up::show(&mut commands, group, mesh, &models.module);
    }
}
