//! The damage model view: what a round meets in the tank on view, the game's damage model and game state only.
//! Its armour and running gear are see-through ([`glass`]), and in them stand its components and the shells
//! aboard, each told at the mouse with its HP and what needs it ([`needs`]).
//!
//! A component is a volume of the sheet as the tank's own model draws it; a shell is the body a round meets in
//! its place (`crate::tank::stowed`). A tank on view is whole, so nothing here shows less than a full HP pool.

use std::collections::{BTreeSet, HashMap};

use bevy::gltf::GltfMaterialName;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::landing::Landing;
use super::{Drawn, Thing, Viewed, When, armour, look, section};
use crate::bake::MeshGeometry;
use crate::ballistics::box_classes::BoxClasses;
use crate::battle_mode::Lineup;
use crate::damage::Part;
use crate::kind::{Kind, KindId};
use crate::render_policy::VisualScope;
use crate::spec::{ComponentSpec, VolumeSpec};
use crate::tank::loading::Racks;
use crate::tank_cut::{Cuts, TankCut};
use crate::warm_up;

mod glass;
mod needs;

pub(crate) use glass::Glass;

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
}

/// The damage model of each tank of the lineup, by [`Kind::id`], and what it is drawn in.
#[derive(Resource)]
pub(super) struct Models {
    of: HashMap<KindId, Model>,
    /// Drawn first, it leaves of all the glass the layer next to the eye.
    veil: Handle<Glass>,
    glass: Handle<Glass>,
    /// Of what is no steel, by its row in `materials.ron`.
    others: HashMap<&'static str, Handle<Glass>>,
    module: Handle<StandardMaterial>,
    crew: Handle<StandardMaterial>,
    shell: Handle<StandardMaterial>,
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
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Glass>::default())
        .add_systems(Startup, forge)
        .add_observer(show_specimens)
        .add_observer(lay);
    section::wearing::<Glass>(app);
}

fn forge(
    lineup: Res<Lineup>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut glasses: ResMut<Assets<Glass>>,
    mut solids: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let look = &look::get().damage;
    let of = (lineup.kinds())
        .map(|kind| (kind.id().clone(), model(kind, &mut meshes)))
        .collect();
    let mut solid = |tint| {
        solids.add(StandardMaterial {
            base_color: look::colour(tint, 1.0),
            metallic: look.metal.0.0,
            perceptual_roughness: look.rough.0.0,
            ..default()
        })
    };
    let others = look.others.iter();
    commands.insert_resource(Models {
        of,
        veil: glasses.add(Glass::veil()),
        glass: glasses.add(Glass::of(look.armour.0)),
        others: others
            .map(|(name, tint)| (&**name, glasses.add(Glass::of(tint.0))))
            .collect(),
        module: solid(look.module.0),
        crew: solid(look.crew.0),
        shell: solid(look.shell.0),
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
    let outside = volumes.keys().map(|node| Block::of(kind, node));
    Model {
        blocks: outside
            .chain((!shells.is_empty()).then_some(Block::Shell))
            .collect(),
        components: components.collect(),
        shells,
    }
}

/// A body with an edge between any two faces. Its vertices are those of a tank's inside, white, so that the warm-up
/// has its specimens ([`super::inside::layout`]).
fn faceted(positions: &[[f32; 3]], indices: &[u32]) -> Mesh {
    let corners: Vec<_> = indices.iter().map(|&at| positions[at as usize]).collect();
    let all = 0..corners.len() as u32;
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![Vec4::ONE; corners.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_computed_flat_normals()
        .with_inserted_indices(Indices::U32(all.collect()))
}

/// Lay each piece of a tank that lands beside its drawing, out of sight until [`super::show`] comes to it.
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
    for volume in landing.volumes(&ready, kind) {
        let block = Block::of(kind, &volume.node);
        let piece = |of: Option<Thing>| {
            (
                Drawn {
                    of,
                    when: When::Met(block),
                },
                volume.mesh.clone(),
                GltfMaterialName(volume.matter.clone()),
                volume.place,
                Visibility::Hidden,
                ChildOf(volume.on),
            )
        };
        let worn = match block {
            Block::Armour | Block::Gear => {
                let glass = (models.others.get(&*volume.matter)).unwrap_or(&models.glass);
                for (name, glass) in [("Veil", &models.veil), ("Glass", glass)] {
                    let worn = MeshMaterial3d(glass.clone());
                    // Light falls on what stands in it.
                    let scope = VisualScope::GLOW;
                    commands.spawn((Name::new(name), piece(None), worn, scope));
                }
                continue;
            }
            Block::Crew => &models.crew,
            Block::Module => &models.module,
            Block::Shell => unreachable!("a shell is no volume of the sheet"),
        };
        let spot = (kind.words().volume(kind.id().year, &volume.node))
            .expect("`Words::fit` refuses a volume without a name");
        let thing = Thing {
            volume: Some(volume.node.clone()),
            ..Thing::from(spot)
        };
        commands.spawn((
            Name::new("Component"),
            piece(Some(thing)),
            MeshMaterial3d(worn.clone()),
        ));
    }
}

/// The glass' specimens for the warm-up, whole and cut. The components' are the armour view's steel's.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    meshes: Res<Assets<Mesh>>,
    models: Res<Models>,
    mut glasses: ResMut<Assets<Glass>>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_EFFECT);
    let whole = [&models.veil, &models.glass].map(Handle::clone);
    let cut = whole.each_ref().map(|glass| {
        let glass = glasses.get(glass).expect("it is held");
        glass.cut_by(TankCut::SPECIMEN)
    });
    let cut = cut.map(|glass| glasses.add(glass));
    for mesh in glbs.tank_layouts(&meshes) {
        for glass in whole.iter().chain(&cut) {
            warm_up::show(&mut commands, group, &mesh, glass);
        }
    }
}
