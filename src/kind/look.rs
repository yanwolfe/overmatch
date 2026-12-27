//! What a client draws each kind with. The server holds none of it, and the simulation reads none
//! of it: a [`Look`] is made of loaded assets, a [`Kind`] of the files read before any schedule.
//!
//! [`Looks`] checks a kind's view files and asks for its glb ONCE and whole, before the first
//! frame: every kind of the [`Lineup`], which holds every tank a match can show, and the one a
//! capture plan names. So the loading screen and the warm-up wait for them, as for the maps their
//! surfaces are drawn with ([`tank_surface`]), and neither is read in a match. When the glb has
//! landed it is read into the kind's [`Look`]. Every root that shows a tank carries the file's
//! [`ViewGlb`] from its spawn and takes the look with the scene ([`show_scenes`]), so whatever
//! reacts to a landed scene finds its look on the root.

use std::collections::BTreeMap;
use std::sync::Arc;

use bevy::app::SceneSpawnerSystems;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::prelude::*;
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};

use super::Kind;
use crate::assets::{PresentationLoads, required_loaded};
use crate::battle_mode::Lineup;
use crate::contact_shade::HullBox;
use crate::geometry_lod::Chains;
use crate::geometry_lod::certificate::{self, Certificate, TrioMember};
use crate::render_policy::VisualScope;
use crate::tank::Tank;
use crate::tank_surface::{self, Livery};
use crate::track::link_view::{self, TrackShoes};

/// One kind's look, shared by every root that shows it, from the frame its scene is spawned.
#[derive(Component)]
#[component(immutable)]
pub(crate) struct Look(Arc<KindLook>);

struct KindLook {
    scene: Handle<WorldAsset>,
    shoes: TrackShoes,
    chains: Chains,
    hull: HullBox,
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

    /// The box its hull keeps the sky from the ground with.
    pub(crate) fn hull(&self) -> HullBox {
        self.0.hull
    }

    /// The same look for another holder: a root that shows it, a belt that hangs from one.
    pub(crate) fn share(&self) -> Self {
        Self(Arc::clone(&self.0))
    }

    /// `scene` with `shoes` and no reduced level of another part, read from no view glb, over the
    /// fixture kind's hull.
    #[cfg(test)]
    pub(crate) fn fixture(scene: Handle<WorldAsset>, shoes: TrackShoes) -> Self {
        Self(Arc::new(KindLook {
            scene,
            shoes,
            chains: Chains::default(),
            hull: HullBox::of(super::fixture()),
        }))
    }
}

/// The view glb a root shows the scene of, from the frame it has landed. [`Looks::view`] alone makes
/// one, so nobody asks for a file, or for a label of it, on its own: Bevy loads the whole file again
/// for a label asked for before the file has landed, and the load that lands second replaces every
/// asset of the first, which tears down and respawns each scene that stands.
#[derive(Component)]
pub(crate) struct ViewGlb(Handle<Gltf>);

/// Every kind this client can show, each asked for once.
#[derive(Resource, Default)]
pub(crate) struct Looks(Vec<Asked>);

struct Asked {
    kind: Kind,
    /// The view glb's path under the asset root.
    file: String,
    glb: Handle<Gltf>,
    certificate: Certificate,
    livery: Livery,
    /// The library visuals the glb's materials name, each with such a material.
    visuals: BTreeMap<&'static str, String>,
    /// Absent while the glb is loading.
    look: Option<Look>,
}

impl Looks {
    /// Check `kind`'s view files, stopping the game on one that cannot be shown, ask for its glb and
    /// hold the loading screen for it. For `PreStartup` alone.
    pub(crate) fn ask(&mut self, kind: &Kind, server: &AssetServer, loads: &mut PresentationLoads) {
        if self.0.iter().any(|asked| asked.kind.id() == kind.id()) {
            return;
        }
        let asked = Asked::new(kind, server);
        (loads.0).push((asked.file.clone(), asked.glb.clone().untyped()));
        self.0.push(asked);
    }

    /// Every kind asked for, with its livery and the library visuals its glb's materials name, each
    /// with such a material: what `tank_surface` asks for the maps of.
    pub(crate) fn surfaces(
        &self,
    ) -> impl Iterator<Item = (&Kind, &Livery, &BTreeMap<&'static str, String>)> {
        (self.0.iter()).map(|asked| (&asked.kind, &asked.livery, &asked.visuals))
    }

    /// What a root that shows a tank of `kind` carries.
    pub(crate) fn view(&self, kind: &Kind) -> ViewGlb {
        ViewGlb(self.asked(kind).glb.clone())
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

    /// The look whose scene a root carrying `glb` shows; `None` while the file is loading.
    fn shown_by(&self, glb: &ViewGlb) -> Option<&Look> {
        (self.0.iter())
            .find(|asked| asked.glb == glb.0)
            .expect("`view` alone makes a `ViewGlb`, and forgets no file it asked for")
            .look
            .as_ref()
    }

    /// Every look made so far, with the glb it was read from.
    pub(crate) fn made(&self) -> impl Iterator<Item = (&Handle<Gltf>, &Look)> {
        (self.0.iter()).filter_map(|asked| Some((&asked.glb, asked.look.as_ref()?)))
    }

    /// Every shipped kind asked for, their glbs ones that never land.
    #[cfg(test)]
    pub(crate) fn unmade() -> Self {
        let root = crate::assets::asset_root();
        let asked = |kind: &Kind| Asked {
            kind: kind.share(),
            file: "fixture.glb".to_owned(),
            glb: Handle::default(),
            certificate: certificate::load(&root, kind.id()),
            livery: Livery::load(kind.id()),
            visuals: BTreeMap::new(),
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
    /// Check `kind`'s certificate, view glb and livery, then ask for the glb.
    fn new(kind: &Kind, server: &AssetServer) -> Self {
        let (root, id) = (crate::assets::asset_root(), kind.id());
        let certificate = certificate::load(&root, id);
        certificate::verify_member(&certificate, &root, id, TrioMember::View);
        let file = super::folder_file(id, TrioMember::View.suffix());
        let document = link_view::view_document(&file);
        link_view::verify_shoes(&document, &file, &kind.sheet().track.shoes);
        tank_surface::verify_rest_document(&document, &file, kind.sheet());
        Self {
            kind: kind.share(),
            glb: server.load(&file),
            file,
            certificate,
            livery: Livery::load(id),
            visuals: tank_surface::worn_visuals(&document),
            look: None,
        }
    }
}

/// Mounted by every composition that shows tanks, offline and online. The server mounts none of it.
pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Looks>()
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
    server: Res<AssetServer>,
    mut looks: ResMut<Looks>,
    mut loads: ResMut<PresentationLoads>,
) {
    for kind in lineup.kinds() {
        looks.ask(kind, &server, &mut loads);
    }
}

/// Show a tank from the batch that creates it. Its scope is the root of its body's rendering policy
/// and has to be there before the first mesh lands: ordinary world geometry, until
/// `sight::mark_view_subject_body` makes it the player's own.
fn show_tank(add: On<Add<Tank>>, kinds: Query<&Kind>, looks: Res<Looks>, mut commands: Commands) {
    let kind = (kinds.get(add.entity)).expect("a tank comes with its Kind, in one batch");
    let shown = (looks.view(kind), VisualScope::WORLD_SOLID);
    commands.entity(add.entity).insert(shown);
}

/// Read each glb that has landed into its kind's look.
fn make_looks(
    mut looks: ResMut<Looks>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    nodes: Res<Assets<GltfNode>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    scenes: Res<Assets<WorldAsset>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for asked in &mut looks.0 {
        if asked.look.is_some() || !required_loaded(&server, &asked.file, &asked.glb) {
            continue;
        }
        const LOADED: &str = "a loaded file's assets are in their stores";
        let glb = gltfs.get(&asked.glb).expect(LOADED);
        let scene =
            (glb.scenes.first()).expect("`verify_shoes` refuses a view glb without a scene");
        let chains = Chains::resolve(&asked.certificate, glb, &gltf_meshes, &asked.file);
        let shoes = TrackShoes::of(
            &asked.kind,
            glb,
            scenes.get(scene).expect(LOADED),
            &nodes,
            &gltf_meshes,
            &chains,
            &mut meshes,
        );
        info!(
            "{}: {} of its {} meshes have certified levels of detail",
            asked.file,
            asked.certificate.chains.len(),
            asked.certificate.mesh_count,
        );
        asked.look = Some(Look(Arc::new(KindLook {
            scene: scene.clone(),
            shoes,
            chains,
            hull: HullBox::of(&asked.kind),
        })));
    }
}

/// Spawn the scene of every [`ViewGlb`] whose look is made, and put the look on its root with it.
fn show_scenes(
    waiting: Query<(Entity, &ViewGlb), Without<WorldAssetRoot>>,
    looks: Res<Looks>,
    mut commands: Commands,
) {
    for (root, glb) in &waiting {
        let Some(look) = looks.shown_by(glb) else {
            continue; // Still loading.
        };
        let scene = WorldAssetRoot(look.scene().clone());
        commands.entity(root).insert((look.share(), scene));
    }
}
