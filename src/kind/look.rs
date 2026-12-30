//! What a client draws each kind with. The server holds none of it, and the simulation reads none
//! of it: a [`Look`] is made of loaded assets, a [`Kind`] of the files read before any schedule.
//!
//! [`Looks`] checks a kind's view files and asks for its glb ONCE and whole, before the first
//! frame: every kind of the [`Lineup`], which holds every tank a match can show, and the one a
//! capture plan names. So the loading screen and the warm-up wait for them, as for the maps their
//! surfaces are drawn with ([`tank_surface`]), and neither is read in a match. When the glb has
//! landed it is read into the kind's [`Look`], whose scene holds the parts of that kind's year alone:
//! no observer of a landing scene meets another year's. Every root that shows a tank carries a
//! [`ViewGlb`] from its spawn and takes the look with the scene ([`show_scenes`]), so whatever
//! reacts to a landed scene finds its look on the root.

use std::sync::Arc;

use bevy::app::SceneSpawnerSystems;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::prelude::*;
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};

use super::Kind;
use super::livery::WornPaint;
use crate::assets::{PresentationLoads, required_loaded};
use crate::battle_mode::Lineup;
use crate::contact_shade;
use crate::geometry_lod::Chains;
use crate::geometry_lod::certificate::{self, Certificate, TrioMember};
use crate::render_policy::VisualScope;
use crate::spec::versions;
use crate::tank::Tank;
use crate::tank_dirt::{self, Dirt};
use crate::tank_slot::{self, Slots};
use crate::tank_surface::coat::Coats;
use crate::tank_surface::{self, SurfacePlan, Surfaces, TankSurfaceMaterial};
use crate::terrain_shadow::TerrainShadow;
use crate::track::link_view::{self, TrackShoes};

/// One kind's look, shared by every root that shows it, from the frame its scene is spawned.
#[derive(Component)]
#[component(immutable)]
pub(crate) struct Look(Arc<KindLook>);

struct KindLook {
    /// The view glb's, without the parts the kind's year lacks.
    scene: Handle<WorldAsset>,
    shoes: TrackShoes,
    chains: Chains,
    surfaces: Surfaces,
}

impl Look {
    pub(crate) fn scene(&self) -> &Handle<WorldAsset> {
        &self.0.scene
    }

    /// The track shoes its belts repeat.
    pub(crate) fn shoes(&self) -> &TrackShoes {
        &self.0.shoes
    }

    /// The certified levels of detail of its meshes.
    pub(crate) fn chains(&self) -> &Chains {
        &self.0.chains
    }

    /// What its worn parts are drawn in.
    pub(crate) fn surfaces(&self) -> &Surfaces {
        &self.0.surfaces
    }

    /// The same look for another holder: a root that shows it, a belt that hangs from one.
    pub(crate) fn share(&self) -> Self {
        Self(Arc::clone(&self.0))
    }

    /// `shoes` and `surfaces` alone, read from no view glb.
    #[cfg(test)]
    pub(crate) fn fixture(shoes: TrackShoes, surfaces: Surfaces) -> Self {
        Self(Arc::new(KindLook {
            scene: Handle::default(),
            shoes,
            chains: Chains::default(),
            surfaces,
        }))
    }
}

/// The kind a root shows, by its view glb, from the frame that has landed. [`Looks::view`] alone makes
/// one, so nobody asks for a file, or for a label of it, on its own: Bevy loads the whole file again
/// for a label asked for before the file has landed, and the load that lands second replaces every
/// asset of the first, which tears down and respawns each scene that stands. It is drawn in its worn
/// paint, the first of its livery where nobody picked one.
#[derive(Component)]
#[require(WornPaint)]
pub(crate) struct ViewGlb(Kind);

impl ViewGlb {
    pub(crate) fn kind(&self) -> &Kind {
        &self.0
    }
}

/// Every kind this client can show, each asked for once.
#[derive(Resource, Default)]
pub(crate) struct Looks(Vec<Asked>);

struct Asked {
    kind: Kind,
    /// The view glb's path under the asset root, one for all the years of a tank.
    file: String,
    glb: Handle<Gltf>,
    certificate: Certificate,
    surfaces: SurfacePlan,
    /// Absent while the glb is loading.
    look: Option<Look>,
}

impl Looks {
    /// Check `kind`'s view files, stopping the game on one that cannot be shown, ask for its glb and
    /// hold the loading screen for it. For `PreStartup` alone.
    pub(crate) fn ask(
        &mut self,
        kind: &Kind,
        coats: &Coats,
        server: &AssetServer,
        loads: &mut PresentationLoads,
    ) {
        if self.0.iter().any(|asked| asked.kind.id() == kind.id()) {
            return;
        }
        let asked = Asked::new(kind, coats, server, loads);
        (loads.0).push((asked.file.clone(), asked.glb.clone().untyped()));
        self.0.push(asked);
    }

    /// What a root that shows a tank of `kind` carries.
    pub(crate) fn view(&self, kind: &Kind) -> ViewGlb {
        ViewGlb(self.asked(kind).kind.share())
    }

    /// The look of `kind`; `None` until its glb has landed and been read.
    pub(crate) fn of(&self, kind: &Kind) -> Option<&Look> {
        self.asked(kind).look.as_ref()
    }

    fn asked(&self, kind: &Kind) -> &Asked {
        (self.0.iter())
            .find(|asked| asked.kind.id() == kind.id())
            .unwrap_or_else(|| panic!("{}: shown, and not asked for at startup", kind.id()))
    }

    /// Every kind asked for, with its tank's certificate.
    pub(crate) fn certified(&self) -> impl Iterator<Item = (&Kind, &Certificate)> {
        (self.0.iter()).map(|asked| (&asked.kind, &asked.certificate))
    }

    /// Every look made so far, with the kind it is of.
    pub(crate) fn made(&self) -> impl Iterator<Item = (&Kind, &Look)> {
        (self.0.iter()).filter_map(|asked| Some((&asked.kind, asked.look.as_ref()?)))
    }

    /// Every shipped kind asked for, their glbs ones that never land.
    #[cfg(test)]
    pub(crate) fn unmade() -> Self {
        let root = crate::assets::asset_root();
        let asked = |kind: &Kind| Asked {
            kind: kind.share(),
            file: "fixture.glb".to_owned(),
            glb: Handle::default(),
            certificate: certificate::load(&root, &kind.id().tank),
            surfaces: SurfacePlan::fixture(),
            look: None,
        };
        Self(super::shipped_kinds().map(asked).collect())
    }

    /// Whether no kind asked for is still without its look.
    pub(crate) fn all_made(&self) -> bool {
        self.0.iter().all(|asked| asked.look.is_some())
    }
}

impl Asked {
    /// Check `kind`'s certificate and view glb, then ask for the glb and its surfaces' maps.
    fn new(
        kind: &Kind,
        coats: &Coats,
        server: &AssetServer,
        loads: &mut PresentationLoads,
    ) -> Self {
        let (root, tank) = (crate::assets::asset_root(), &kind.id().tank);
        let certificate = certificate::load(&root, tank);
        certificate::verify_member(&certificate, &root, tank, TrioMember::View);
        let file = super::folder_file(tank, TrioMember::View.suffix());
        let document = link_view::view_document(&file);
        link_view::verify_shoes(&document, &file, &kind.sheet().track.shoes);
        let surfaces = SurfacePlan::of(&document, &file, &certificate, kind, coats, server, loads);
        Self {
            kind: kind.share(),
            glb: server.load(&file),
            file,
            certificate,
            surfaces,
            look: None,
        }
    }
}

/// Mounted by every composition that shows tanks, offline and online. The server mounts none of it.
pub(crate) fn plugin(app: &mut App) {
    app.add_plugins((
        tank_slot::plugin,
        tank_surface::plugin,
        contact_shade::plugin,
        tank_dirt::plugin,
    ))
    .init_resource::<Looks>()
    .init_resource::<PresentationLoads>()
    .add_observer(show_tank)
    .add_systems(PreStartup, ask_for_the_lineup)
    .add_systems(
        Update,
        make_looks.run_if(|looks: Res<Looks>| !looks.all_made()),
    )
    .add_systems(
        SpawnScene,
        show_scenes
            .run_if(any_with_component::<ViewGlb>)
            .before(SceneSpawnerSystems::WorldInstanceSpawn),
    );
}

/// Ask for every kind the lineup fields.
fn ask_for_the_lineup(
    lineup: Res<Lineup>,
    coats: Res<Coats>,
    server: Res<AssetServer>,
    mut looks: ResMut<Looks>,
    mut loads: ResMut<PresentationLoads>,
) {
    for kind in lineup.kinds() {
        looks.ask(kind, &coats, &server, &mut loads);
    }
}

/// Show a tank from the batch that creates it. Its scope is the root of its body's rendering policy
/// and has to be there before the first mesh lands: ordinary world geometry, until
/// `sight::mark_drawn_bodies` makes it the player's own.
fn show_tank(add: On<Add<Tank>>, kinds: Query<&Kind>, looks: Res<Looks>, mut commands: Commands) {
    let kind = (kinds.get(add.entity)).expect("a tank comes with its Kind, in one batch");
    let shown = (looks.view(kind), VisualScope::WORLD_SOLID);
    commands.entity(add.entity).insert(shown);
}

/// Read each glb that has landed into its kind's look.
#[expect(
    clippy::too_many_arguments,
    reason = "a store for each kind of asset a look is read from or made of"
)]
fn make_looks(
    mut looks: ResMut<Looks>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    nodes: Res<Assets<GltfNode>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    types: Res<AppTypeRegistry>,
    mut scenes: ResMut<Assets<WorldAsset>>,
    standard: Res<Assets<StandardMaterial>>,
    terrain_shadow: Res<TerrainShadow>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: ResMut<Assets<TankSurfaceMaterial>>,
) {
    for asked in &mut looks.0 {
        if asked.look.is_some() || !required_loaded(&server, &asked.file, &asked.glb) {
            continue;
        }
        const LOADED: &str = "a loaded file's assets are in their stores";
        let glb = gltfs.get(&asked.glb).expect(LOADED);
        let scene =
            (glb.scenes.first()).expect("`verify_shoes` refuses a view glb without a scene");
        let landed = scenes.get(scene).expect(LOADED);
        let landed = of_year(landed, asked.kind.parts(), &types);
        let chains = Chains::resolve(&asked.certificate, glb, &gltf_meshes, &asked.file);
        let shoes = TrackShoes::of(
            &asked.kind,
            glb,
            &landed,
            &nodes,
            &gltf_meshes,
            &chains,
            &mut meshes,
        );
        let surfaces =
            (asked.surfaces).make(&landed.world, &standard, &mut surfaces, &terrain_shadow);
        info!(
            "{}: {} of its {} meshes have certified levels of detail",
            asked.file,
            asked.certificate.chains.len(),
            asked.certificate.mesh_count,
        );
        asked.look = Some(Look(Arc::new(KindLook {
            scene: scenes.add(landed),
            shoes,
            chains,
            surfaces,
        })));
    }
}

/// `file`, a view glb's scene, without the nodes `parts` lacks and all that hangs under them.
fn of_year(file: &WorldAsset, parts: &versions::Parts, types: &AppTypeRegistry) -> WorldAsset {
    let mut scene = (file.clone_with(types))
        .expect("the game registers every type its glTF loader puts in a scene");
    // A primitive hangs under its node and is named after its mesh, which may bear a part's name.
    let mut nodes = (scene.world).query_filtered::<(Entity, &Name), Without<Mesh3d>>();
    let lacking: Vec<Entity> = (nodes.iter(&scene.world))
        .filter(|(_, name)| parts.lacks.contains(name.as_str()))
        .map(|(node, _)| node)
        .collect();
    assert_eq!(
        lacking.len(),
        parts.lacks.len(),
        "`SurfacePlan::of` refuses a view glb in which a part is not one node"
    );
    for part in lacking {
        scene.world.despawn(part);
    }
    scene
}

/// Why a tank whose scene has landed has both ([`show_scenes`]).
pub(crate) const WITH_ITS_SCENE: &str = "a tank takes look and slot with its scene, in one batch";

/// Spawn the scene of every [`ViewGlb`] whose look is made, and put the look, a slot and the dirt its
/// livery starts it with on its root with it.
fn show_scenes(
    waiting: Query<(Entity, &ViewGlb), Without<WorldAssetRoot>>,
    looks: Res<Looks>,
    mut commands: Commands,
) {
    for (root, glb) in &waiting {
        let Some(look) = looks.of(&glb.0) else {
            continue; // Still loading.
        };
        let dirt = Dirt::of(&glb.0);
        let shown = (look.share(), WorldAssetRoot(look.scene().clone()), dirt);
        // The slot is taken as it is put on the root, so none is lost with a root that goes first.
        commands
            .entity(root)
            .queue(move |mut root: EntityWorldMut| {
                let slot = root.resource_mut::<Slots>().take();
                root.insert((shown, slot));
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scene a year stands with has none of the nodes it lacks, nor what hangs from them, and all
    /// the rest: the player would else see one year's turret walls through another's. A primitive is
    /// named after its mesh, and one named as a lacking part belongs to a part that stays. Mutants: a
    /// node taken out alone, a primitive taken for it, the file's own scene changed, which every year is
    /// copied from.
    #[test]
    fn a_year_s_scene_has_no_node_of_a_part_it_lacks() {
        let types = AppTypeRegistry::default();
        {
            let mut types = types.write();
            types.register::<Name>();
            types.register::<ChildOf>();
            types.register::<Children>();
            types.register::<Mesh3d>();
            types.register::<Transform>();
            types.register::<GlobalTransform>();
            types.register::<bevy::transform::components::TransformTreeChanged>();
        }
        let mut file = World::new();
        let mesh = || (Name::new("Lid_Split"), Mesh3d::default());
        file.spawn((
            Name::new("Turret"),
            children![
                mesh(),
                (Name::new("Lid_Whole"), children![Name::new("Hinge")]),
                (Name::new("Lid_Split"), children![mesh(), Name::new("Leaf")]),
            ],
        ));
        let file = WorldAsset::new(file);
        let year = versions::Parts {
            has: ["Lid_Whole".to_owned()].into(),
            lacks: ["Lid_Split".to_owned()].into(),
        };
        let named = |mut scene: WorldAsset| {
            let world = &mut scene.world;
            let mut names: Vec<String> = (world.query::<&Name>().iter(world))
                .map(Name::to_string)
                .collect();
            names.sort();
            names
        };
        let of = |parts: &versions::Parts| named(of_year(&file, parts, &types));
        assert_eq!(of(&year), ["Hinge", "Lid_Split", "Lid_Whole", "Turret"]);
        assert_eq!(of(&versions::Parts::default()).len(), 7);
    }
}
