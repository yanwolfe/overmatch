//! A kind of tank: everything one tank folder says of one year, read and checked before any schedule
//! runs.
//!
//! Every tank carries its [`Kind`] from the batch that creates it, and whoever needs a fact about a
//! tank asks that tank. [`Kinds`] answers to a name written in data, and offers no first, only or
//! list of kinds, so nothing can ask the world for "the tank's" facts. What a client draws a kind
//! with is its [`Look`]. The design and what it rejected:
//! `.agents/docs/design/tank-kinds.md`.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::world::DeferredWorld;
use bevy::prelude::*;

use crate::bake::{
    Check, Finding, MeshGeometry, Severity, Stage, Subject, TankAsset, TankBlueprint, by_year,
    read_asset, read_sheet, render,
};
use crate::ballistics::spall_cone::BurstFields;
use crate::damage_cam::shapes;
use crate::damage_cam::wire::ShotVocabulary;
use crate::geometry_lod::certificate::{CertifiedModel, TrioMember, certified, member_path};
use crate::rounds::RoundRegistry;
use crate::spec::TankSpec;
use crate::spec::versions::Parts;
#[cfg(any(feature = "dev_ui", test))]
use crate::spec::versions::Version;
use crate::substances::SubstanceRegistry;
use crate::tank::Body;
use crate::tank::belt::{Belts, belt_name};
use crate::tank::shell_load::ShellLoad;
use crate::tank::stowed::shell_name;
use crate::tank_surface::marks::Marks;
use crate::track::contact::bump_stop::TrackColliders;
use crate::track::rig_geom::RigGeom;
use crate::track::running_gear::{Drivetrain, RunningGear};
use crate::track::side::Side;

mod aim_chain;
mod folders;
pub(crate) mod history;
pub(crate) mod livery;
pub(crate) mod look;
pub(crate) mod stance;
pub(crate) mod words;
/// Every tank folder's sheet, livery, words and history as `(id, text)`, each list in byte order of the id.
/// Written by `build.rs`.
mod index {
    include!(concat!(env!("OUT_DIR"), "/tank_files.rs"));
}

pub(crate) use folders::file as folder_file;
use history::{History, Variant};
use index::{TANK_HISTORIES, TANK_LIVERIES, TANK_SHEETS, TANK_WORDS};
use livery::Livery;
pub(crate) use look::{Look, Looks};
pub use stance::stances;
use words::Words;

static FOLDER: Check = Check {
    id: "KIND.FOLDER",
    stage: Stage::Consumer,
    severity: Severity::Error,
    law: "a tank's id is its folder's name, each of its files is `<id><suffix>`, its sheet, its \
          livery, its words and its history are among them, and this build embeds all four",
};
static LIVERY: Check = Check {
    id: "KIND.LIVERY",
    stage: Stage::Consumer,
    severity: Severity::Error,
    law: "a tank has paints to pick from and a number to wear, each of them drawable",
};
static WORDS: Check = Check {
    id: "KIND.WORDS",
    stage: Stage::Consumer,
    severity: Severity::Error,
    law: "a player can read what each plate of a tank is called and what it is made of, and no name \
          is left over from a plate no year of it has",
};
static HISTORY: Check = Check {
    id: "KIND.HISTORY",
    stage: Stage::Consumer,
    severity: Severity::Error,
    law: "a player can read what each variant and each paint of a tank is, and where that was read",
};
static RUNNING_GEAR: Check = Check {
    id: "KIND.RUNNING_GEAR",
    stage: Stage::Consumer,
    severity: Severity::Error,
    law: "the declared belt closes around the model's measured wheels over the suspension's whole \
          travel, the declared drivetrain turns it, and its shoes make a plate a round can meet",
};
static NAMES: Check = Check {
    id: "KIND.NAMES",
    stage: Stage::Consumer,
    severity: Severity::Error,
    law: "a record of a hit knows each volume of a tank by a name of its own, the tracks and the \
          stowed shells, which are no nodes of the model, included",
};
static AIM_CHAIN: Check = Check {
    id: "KIND.AIM_CHAIN",
    stage: Stage::Consumer,
    severity: Severity::Error,
    law: "the tank has a gunner's yaw and pitch, and every part that moves them is a declared \
          servo, whose angle every peer is sent",
};

/// What data calls a kind, written `<tank>/<year>`. A file of a tank's folder is every year's, so
/// whatever reads one takes the `tank` alone.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct KindId {
    /// The folder's name.
    pub tank: String,
    pub year: u16,
}

impl std::fmt::Display for KindId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.tank, self.year)
    }
}

/// One tank's kind, shared by every tank of it. The sim reads it; it never changes.
#[derive(Component)]
#[component(immutable)]
pub(crate) struct Kind(Arc<KindData>);

struct KindData {
    id: KindId,
    /// As [`Kind::place`].
    place: u8,
    blueprint: TankBlueprint,
    body: Body,
    running_gear: RunningGear,
    drivetrain: Drivetrain,
    crew_face: Option<f32>,
    texts: Arc<Texts>,
    /// As [`Kind::dressing`].
    dressing: OnceLock<Vec<(usize, MeshGeometry)>>,
}

/// What a tank's folder says of all its years beside the sheet.
struct Texts {
    livery: Livery,
    words: Words,
    history: History,
}

impl Kind {
    pub(crate) fn id(&self) -> &KindId {
        &self.0.id
    }

    /// The sheet's path under the asset root, for a message that sends its author there.
    pub(crate) fn file(&self) -> &str {
        &self.0.blueprint.file
    }

    /// Its place among the shipped kinds, which is what the wire sends of it: the tanks in byte
    /// order, the years of each rising.
    pub(crate) fn place(&self) -> u8 {
        self.0.place
    }

    pub(crate) fn sheet(&self) -> &TankSpec {
        &self.0.blueprint.spec
    }

    /// The top nodes of its tank's fits: a model file holds every year's.
    pub(crate) fn parts(&self) -> &Parts {
        &self.0.blueprint.parts
    }

    /// The model's geometry, what a spawn assembles from it, and how it stands on the ground.
    pub(crate) fn body(&self) -> &Body {
        &self.0.body
    }

    /// What is drawn of it and no round meets ([`crate::bake::dressing`]). Read when first asked for: a client draws it in
    /// the picture of a hit and asks while the game loads, a server never does and so never holds it.
    pub(crate) fn dressing(&self) -> &[(usize, MeshGeometry)] {
        self.0.dressing.get_or_init(|| {
            let root = crate::assets::asset_root();
            let model = certified(&root, &self.id().tank, TrioMember::Sim);
            crate::bake::dressing(&model, self.sheet(), &self.0.blueprint.geometry)
        })
    }

    /// Whether nobody has asked for its dressing.
    #[cfg(test)]
    pub(crate) fn is_undressed(&self) -> bool {
        self.0.dressing.get().is_none()
    }

    /// The mean face (m²) of its crew stations as they stand in the model, by which the pen cam
    /// draws how far debris counts (`pen_cam::potency`); `None` for a tank with no crew station.
    pub(crate) fn crew_face(&self) -> Option<f32> {
        self.0.crew_face
    }

    /// The paints its player picks from, and its number's place.
    pub(crate) fn livery(&self) -> &Livery {
        &self.0.texts.livery
    }

    /// What a player reads of its parts.
    pub(crate) fn words(&self) -> &Words {
        &self.0.texts.words
    }

    /// Which variant of its tank it is.
    pub(crate) fn variant(&self) -> &Variant {
        self.history().variant(self.id().year)
    }

    pub(crate) fn history(&self) -> &History {
        &self.0.texts.history
    }

    pub(crate) fn drivetrain(&self) -> &Drivetrain {
        &self.0.drivetrain
    }

    pub(crate) fn running_gear(&self) -> &RunningGear {
        &self.0.running_gear
    }

    /// Spawn a tank of this kind with its whole simulation body and its usual shells, `root` on its
    /// root entity.
    pub(crate) fn spawn<B: Bundle>(&self, commands: &mut Commands, root: B) -> Entity {
        self.spawn_with(commands, &ShellLoad::usual(self.sheet()), root)
    }

    /// [`spawn`](Self::spawn) with the shells its player chose.
    pub(crate) fn spawn_with<B: Bundle>(
        &self,
        commands: &mut Commands,
        load: &ShellLoad,
        root: B,
    ) -> Entity {
        crate::tank::spawn_authority(commands, self.body(), load, (self.share(), root))
    }

    /// The same kind for another holder: a lineup that fields it, a spawn waiting for its commit, a
    /// root assembled elsewhere.
    pub(crate) fn share(&self) -> Self {
        Self(Arc::clone(&self.0))
    }

    /// This kind with its sheet edited, rebuilt and checked whole; tanks of this one keep it.
    #[cfg(any(feature = "dev_ui", test))]
    pub(crate) fn retuned(&self, edit: impl FnOnce(&mut TankSpec)) -> Result<Self, Vec<Finding>> {
        let mut version = self.version();
        edit(&mut version.spec);
        let model = certified(
            &crate::assets::asset_root(),
            &self.id().tank,
            TrioMember::Sim,
        );
        let asset = read_asset(&model, version, &SubstanceRegistry::shipped())?;
        let texts = Arc::clone(&self.0.texts);
        Self::build(self.id().clone(), self.place(), texts, &model, asset)
    }

    /// The year of its tank's sheet it was read from.
    #[cfg(any(feature = "dev_ui", test))]
    pub(crate) fn version(&self) -> Version {
        Version {
            year: self.id().year,
            spec: self.sheet().clone(),
            parts: self.parts().clone(),
        }
    }

    /// This kind with its derived parts edited, for a fixture no sheet declares.
    #[cfg(test)]
    pub(crate) fn refitted(&self, edit: impl FnOnce(&mut RunningGear, &mut Drivetrain)) -> Self {
        let KindData {
            id,
            place,
            blueprint,
            running_gear,
            drivetrain,
            crew_face,
            texts,
            ..
        } = &*self.0;
        let (mut running_gear, mut drivetrain) = (running_gear.clone(), drivetrain.clone());
        edit(&mut running_gear, &mut drivetrain);
        let friction = blueprint.spec.track.friction();
        let colliders = TrackColliders::new(&running_gear, friction);
        let belts = Belts::new(&blueprint.spec.track, &running_gear)
            .unwrap_or_else(|fault| panic!("the refitted gear: {fault}"));
        Self(Arc::new(KindData {
            id: id.clone(),
            place: *place,
            blueprint: blueprint.clone(),
            body: Body::new(blueprint, colliders, belts),
            running_gear,
            drivetrain,
            crew_face: *crew_face,
            texts: Arc::clone(texts),
            dressing: OnceLock::new(),
        }))
    }

    /// Every part of a kind, each from the ones before it: the aim chain's gate, running gear
    /// measured off `model`, drivetrain on the measured radii, support law, body.
    fn build(
        id: KindId,
        place: u8,
        texts: Arc<Texts>,
        model: &CertifiedModel,
        asset: TankAsset,
    ) -> Result<Self, Vec<Finding>> {
        let blueprint = TankBlueprint::new(folder_file(&id.tank, folders::SHEET), asset);
        let refused = |check: &'static Check, fault: String, repair: &str| {
            let sheet = Subject::spec(Path::new(&blueprint.file));
            vec![Finding::new(check, sheet, fault, repair)]
        };
        let places = blueprint.spec.racks().map_or(0, |(_, places)| places.len());
        let mut made = (Side::ALL.into_iter().map(|side| belt_name(side).to_owned()))
            .chain((0..places).map(shell_name));
        if let Some(name) = made.find(|name| blueprint.spec.volumes.contains_key(name)) {
            return Err(refused(
                &NAMES,
                format!("volumes: {name:?} is the name of a track or a stowed shell"),
                "give the model's node another name",
            ));
        }
        aim_chain::admit(&blueprint.spec, &blueprint.geometry).map_err(|fault| {
            refused(
                &AIM_CHAIN,
                fault.to_string(),
                "author the gunner's station, and hang its two servos from static frames and \
                 declared servos alone",
            )
        })?;
        let (geometry, ride, transmission, inertia) =
            RigGeom::build(&blueprint, model).map_err(|fault| {
                refused(
                    &RUNNING_GEAR,
                    fault.to_string(),
                    "correct the named field of the sheet, or the named node of the model",
                )
            })?;
        let (running_gear, drivetrain) =
            RunningGear::with_drivetrain(&blueprint, geometry, ride, transmission, inertia);
        let colliders = TrackColliders::new(&running_gear, blueprint.spec.track.friction());
        let belts = Belts::new(&blueprint.spec.track, &running_gear).map_err(|fault| {
            refused(
                &RUNNING_GEAR,
                fault.to_string(),
                "correct the named field of the sheet",
            )
        })?;
        let body = Body::new(&blueprint, colliders, belts);
        let crew_face = shapes::crew_face(&blueprint.geometry, &blueprint.spec);
        Ok(Self(Arc::new(KindData {
            id,
            place,
            blueprint,
            body,
            running_gear,
            drivetrain,
            crew_face,
            texts,
            dressing: OnceLock::new(),
        })))
    }
}

/// The `on_add` hook of whatever only a tank holds. Every reader asks the tank, so one without a
/// kind would drop out of each unseen. A hook, which runs on a whole entity: a required component's
/// constructor that panics leaves Bevy a half-written row, and dropping that world crashes.
pub(crate) fn admit_tank(world: DeferredWorld, HookContext { entity, .. }: HookContext) {
    assert!(
        world.get::<Kind>(entity).is_some(),
        "{entity}: a tank and its belts come with their Kind, in the batch that creates them"
    );
}

/// Every kind this build ships, each at its [`Kind::place`].
#[derive(Resource)]
pub(crate) struct Kinds(Vec<Kind>);

impl Kinds {
    /// Read every tank folder under the asset root `root`, or say everything wrong with them. A
    /// certificate, a shoe or a body that cannot be read panics naming its file.
    pub(crate) fn load(root: &Path) -> Result<Self, Vec<Finding>> {
        let folders = folders::tank_ids(root).map_err(|fault| {
            vec![Finding::new(
                &FOLDER,
                Subject::folder(fault.path()),
                fault.to_string(),
                "rename, add or remove the file the measurement names",
            )]
        })?;
        let mut findings: Vec<Finding> = folders
            .iter()
            .filter(|&id| !TANK_SHEETS.iter().any(|(embedded, _)| embedded == id))
            .map(|id| {
                Finding::new(
                    &FOLDER,
                    Subject::folder(&root.join(id)),
                    "this build embeds nothing of the folder",
                    "touch build.rs and build again: cargo watches the files it knows, not \
                     assets/ for a new folder",
                )
            })
            .collect();
        let substances = SubstanceRegistry::shipped();
        let mut kinds = Vec::new();
        let texts = (TANK_LIVERIES.iter()).zip(TANK_WORDS).zip(TANK_HISTORIES);
        for ((tank, sheet), (((_, livery), (_, words)), (_, history))) in
            TANK_SHEETS.iter().zip(texts)
        {
            let texts = [*sheet, *livery, *words, *history];
            match Self::read(root, tank, texts, kinds.len(), &substances) {
                Ok(years) => kinds.extend(years),
                Err(refused) => findings.extend(refused),
            }
        }
        if findings.is_empty() {
            Ok(Self(kinds))
        } else {
            Err(findings)
        }
    }

    /// Every year of `tank`, from its folder under `root` and its embedded sheet, livery, words and
    /// history, the first of them at `place`. The model is the sim artifact (ADR-0035), the one file the server
    /// and the clients all open, so every peer walks and drives on the same accessor bytes.
    fn read(
        root: &Path,
        tank: &str,
        [sheet, livery, words, history]: [&str; 4],
        place: usize,
        substances: &SubstanceRegistry,
    ) -> Result<Vec<Kind>, Vec<Finding>> {
        let subject = Subject::spec(Path::new(&folder_file(tank, folders::SHEET)));
        let versions = crate::provenance::with_shipped_policy(|| read_sheet(subject, sheet))?;
        let years = versions.len();
        let refused = |check: &'static Check, suffix: &str, fault: String| {
            let file = folder_file(tank, suffix);
            let subject = Subject::folder(Path::new(&file));
            vec![Finding::new(check, subject, fault, "correct what it names")]
        };
        let livery =
            crate::provenance::with_shipped_policy(|| Livery::parse(livery, Marks::shipped()))
                .map_err(|fault| refused(&LIVERY, folders::LIVERY, fault))?;
        let words = Words::parse(words).map_err(|fault| refused(&WORDS, folders::WORDS, fault))?;
        let history =
            History::parse(history).map_err(|fault| refused(&HISTORY, folders::HISTORY, fault))?;
        let texts = Arc::new(Texts {
            livery,
            words,
            history,
        });
        let model = certified(root, tank, TrioMember::Sim);
        let (mut kinds, mut faulty) = (Vec::new(), Vec::new());
        for (nth, version) in versions.into_iter().enumerate() {
            let year = version.year;
            let place = u8::try_from(place + nth)
                .expect("a kind rides the wire as one byte: widen Kind::place for this year");
            let tank = tank.to_owned();
            let kind = read_asset(&model, version, substances).and_then(|asset| {
                let id = KindId { tank, year };
                Kind::build(id, place, Arc::clone(&texts), &model, asset)
            });
            match kind {
                Ok(kind) => kinds.push(kind),
                Err(findings) => faulty.push((year, findings)),
            }
        }
        if !faulty.is_empty() {
            return Err(by_year(years, faulty));
        }
        (texts.words.fit(&kinds)).map_err(|fault| refused(&WORDS, folders::WORDS, fault))?;
        (texts.history.fit(&kinds, &texts.livery))
            .map_err(|fault| refused(&HISTORY, folders::HISTORY, fault))?;
        Ok(kinds)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Kind> {
        self.0.iter()
    }

    /// The same kinds for a test's app.
    #[cfg(test)]
    pub(crate) fn share(&self) -> Self {
        Self(self.0.iter().map(Kind::share).collect())
    }

    /// The kind data calls `name`, as [`KindId`] is written.
    pub(crate) fn named(&self, name: &str) -> Result<&Kind, UnknownKind> {
        (self.0.iter())
            .find(|kind| kind.id().to_string() == name)
            .ok_or_else(|| UnknownKind {
                name: name.to_owned(),
                known: self.0.iter().map(|kind| kind.id().to_string()).collect(),
            })
    }
}

/// A name in data that no year of a tank answers to. The reader adds the file that says it.
#[derive(Debug)]
pub(crate) struct UnknownKind {
    name: String,
    known: Vec<String>,
}

impl std::fmt::Display for UnknownKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "no tank is named {:?}; name one of [{}], or add a tank folder or a year to a sheet",
            self.name,
            self.known.join(", ")
        )
    }
}

impl std::error::Error for UnknownKind {}

/// The sheet of the kind data calls `name`, for a record read where no kind is.
pub(crate) fn sheet_named(name: &str) -> Result<TankSpec, String> {
    let unknown = || format!("no tank is named {name:?}");
    let (tank, year) = name.split_once('/').ok_or_else(unknown)?;
    let (_, sheet) = (TANK_SHEETS.iter())
        .find(|(folder, _)| *folder == tank)
        .ok_or_else(unknown)?;
    let versions = crate::provenance::with_shipped_policy(|| crate::spec::versions::read(sheet))?;
    (versions.into_iter())
        .find(|version| version.year.to_string() == year)
        .map(|version| version.spec)
        .ok_or_else(unknown)
}

/// The words the shot records of tanks of `kinds` are told in: the kinds' own, the shipped rounds'
/// and the shape a burst is thrown in. The game's damage model, game state only.
pub(crate) fn shot_vocabulary<'a>(kinds: impl IntoIterator<Item = &'a Kind>) -> ShotVocabulary {
    ShotVocabulary::new(
        (kinds.into_iter())
            .map(|kind| (kind.id().to_string(), kind.body().geometry(), kind.sheet())),
        RoundRegistry::shipped(),
        BurstFields::shipped(),
    )
}

/// What two peers must hold alike to share a match's tanks: every folder's name, sheet, livery and sim
/// model, which say every kind and every paint, and the place of each on the wire. The handshake states
/// it before any app exists.
pub(crate) fn content_digest(root: &Path) -> u64 {
    let models: Vec<Vec<u8>> = TANK_SHEETS
        .iter()
        .map(|(id, _)| {
            let path = member_path(root, id, TrioMember::Sim);
            std::fs::read(&path)
                .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()))
        })
        .collect();
    digest(TANK_SHEETS.iter().zip(TANK_LIVERIES).zip(&models).map(
        |(((id, sheet), (_, livery)), model)| {
            [
                id.as_bytes(),
                sheet.as_bytes(),
                livery.as_bytes(),
                model.as_slice(),
            ]
        },
    ))
}

/// Fold each folder's name, sheet, livery and model, each led by its length so no byte can move
/// between them.
fn digest<'a>(folders: impl Iterator<Item = [&'a [u8]; 4]>) -> u64 {
    use crate::fingerprint::{FNV_OFFSET_BASIS, fnv1a_64};
    folders.flatten().fold(
        fnv1a_64(FNV_OFFSET_BASIS, b"overmatch-kinds-v2"),
        |hash, part| fnv1a_64(fnv1a_64(hash, &(part.len() as u64).to_le_bytes()), part),
    )
}

/// Load every kind as the app is composed, so that no schedule runs in a world without them.
pub(crate) fn plugin(app: &mut App) {
    let root = crate::assets::asset_root();
    let begun = std::time::Instant::now();
    let kinds = Kinds::load(&root).unwrap_or_else(|findings| {
        panic!(
            "the tanks under {} cannot be fielded:\n{}",
            root.display(),
            render(&findings)
        )
    });
    info!(
        "{} tank kinds read and checked in {:.0} ms",
        kinds.0.len(),
        begun.elapsed().as_secs_f64() * 1e3
    );
    app.insert_resource(kinds);
}

/// Every shipped tank's folder.
#[cfg(test)]
pub(crate) fn shipped_tanks() -> impl Iterator<Item = &'static str> {
    TANK_SHEETS.iter().map(|(id, _)| *id)
}

/// Every shipped kind, for a test that needs some of them.
#[cfg(test)]
pub(crate) fn shipped_kinds() -> impl Iterator<Item = &'static Kind> {
    shipped().0.iter()
}

/// The kind a test stands on where any would do: the shipped lineup's first.
#[cfg(test)]
pub(crate) fn fixture() -> &'static Kind {
    static FIXTURE: std::sync::LazyLock<Kind> = std::sync::LazyLock::new(|| {
        (crate::battle_mode::BattleMode::shipped().lineup(shipped()))
            .deal(0)
            .share()
    });
    &FIXTURE
}

/// A shipped kind built with `need`, for a test of a law that only some constructions have.
#[cfg(test)]
pub(crate) fn shipped_with(need: &str, built: impl Fn(&TankSpec) -> bool) -> &'static Kind {
    shipped_kinds()
        .find(|kind| built(kind.sheet()))
        .unwrap_or_else(|| panic!("no shipped tank folder has {need}"))
}

/// The [`fixture`] kind's model under another `sheet`, for a test that edits one.
#[cfg(test)]
pub(crate) fn on_sheet(sheet: TankSpec) -> Kind {
    fixture()
        .retuned(|declared| *declared = sheet)
        .unwrap_or_else(|findings| panic!("{}", render(&findings)))
}

/// The shipped kinds, read once for every test that asks.
#[cfg(test)]
pub(crate) fn shipped() -> &'static Kinds {
    static SHIPPED: std::sync::LazyLock<Kinds> = std::sync::LazyLock::new(|| {
        Kinds::load(&crate::assets::asset_root())
            .unwrap_or_else(|findings| panic!("{}", render(&findings)))
    });
    &SHIPPED
}

#[cfg(test)]
mod tests {
    use avian3d::prelude::Mass;

    use super::*;
    use crate::spec::VolumeSpec;
    use crate::tank::{TankServos, WeaponGate, WeaponGateState};

    /// Tanks of every shipped kind in one world are each built from their own folder and year: the
    /// body the root carries, its plates, the belt and the gear ladder are the ones that year's own
    /// sheet declares. A kind built from another's sheet or model, a tank handed another's kind, or two
    /// kinds at one place on the wire, fails here.
    #[test]
    fn tanks_of_two_kinds_share_a_world_and_no_fact() {
        let kinds = shipped();
        let mut world = World::new();
        let mut tanks: Vec<(Entity, TankSpec)> = Vec::new();
        for (tank, sheet) in TANK_SHEETS {
            let read = || crate::spec::versions::read(sheet).unwrap();
            for Version { year, spec, .. } in crate::provenance::with_shipped_policy(read) {
                let kind = kinds.named(&format!("{tank}/{year}")).unwrap();
                let tank = kind.spawn(&mut world.commands(), Transform::IDENTITY);
                tanks.push((tank, spec));
            }
        }
        world.flush();
        let places: std::collections::HashSet<u8> = kinds.0.iter().map(Kind::place).collect();
        assert_eq!(places.len(), tanks.len());
        assert!(
            tanks
                .windows(2)
                .any(|pair| pair[0].1.mass != pair[1].1.mass),
            "the fixture needs two kinds that differ"
        );
        for (tank, sheet) in tanks {
            let kind = world.get::<Kind>(tank).expect("a tank carries its kind");
            let id = kind.id();
            assert_eq!(kind.sheet().display_name, sheet.display_name, "{id}");
            assert_eq!(world.get::<Mass>(tank).unwrap().0, sheet.mass, "{id}");
            let geometry = kind.body().geometry();
            assert!(
                (sheet.volumes.keys()).all(|plate| geometry.is_ballistic(plate))
                    && geometry.ballistic_volumes.len() == sheet.volumes.len(),
                "{id}"
            );
            assert_eq!(
                world.get::<TankServos>(tank).unwrap().states.len(),
                sheet.servos.len(),
                "{id}"
            );
            let WeaponGate {
                weapons: gate,
                spare,
            } = world.get::<WeaponGate>(tank).unwrap();
            assert_eq!(gate.len(), sheet.weapons.len(), "{id}");
            let (unit, units) = (sheet.belts.as_ref()).map_or((0, 0), |belts| {
                (u32::from(belts.unit.0.get()), u32::from(belts.spare.0))
            });
            assert_eq!(*spare, unit * units, "{id}");
            let mut weapons: Vec<_> = sheet.weapons.iter().collect();
            weapons.sort_by_key(|(name, _)| *name);
            for (state, (_, weapon)) in gate.iter().zip(weapons) {
                match state {
                    WeaponGateState::Shells(supply) => {
                        assert_eq!(supply.left(), weapon.usual_load(), "{id}");
                    }
                    WeaponGateState::Belt(belt) => assert_eq!(belt.rounds, unit, "{id}"),
                }
            }
            assert_eq!(
                kind.running_gear().geometry().link_count,
                sheet.track.link_count,
                "{id}"
            );
            assert_eq!(
                kind.drivetrain().trans().gears_fwd.len(),
                (sheet.track.powertrain.transmission.gearbox)
                    .forward_speeds_kmh
                    .0
                    .len(),
                "{id}"
            );
        }
    }

    /// A name no year of a tank answers to is refused with the name and the ones there are: a lineup or a
    /// replay that fell back to some kind would play another tank than its data says.
    #[test]
    fn an_unknown_name_is_refused_with_the_known_ones() {
        // A tank without its year is no kind either.
        for name in ["no such tank", TANK_SHEETS[0].0] {
            let refused = (shipped().named(name))
                .err()
                .expect("no kind has this name")
                .to_string();
            assert!(refused.contains(&format!("{name:?}")), "{refused}");
            for kind in shipped_kinds() {
                let id = kind.id().to_string();
                assert!(refused.contains(&id), "{id}: {refused}");
            }
        }
    }

    /// An edited sheet is a kind of its own, checked as a shipped one is: the edit reaches the
    /// parts derived from it, the kind it came from stays as it was, and an edit no belt can follow
    /// is refused naming the sheet and the field. The tuning tools rely on it.
    #[test]
    fn a_retuned_kind_is_built_and_refused_as_a_shipped_one() {
        let kind = fixture();
        let mass = kind.sheet().mass;
        let heavier = kind
            .retuned(|sheet| sheet.mass *= 1.01)
            .unwrap_or_else(|findings| panic!("{}", render(&findings)));
        let stiffness = |kind: &Kind| kind.running_gear().params().support_stiffness_per_m;
        assert!(stiffness(&heavier) > stiffness(kind));
        assert_eq!(kind.sheet().mass, mass);

        // FIXTURE DATA: three repeats of the shoe list close around no running gear.
        let refused = kind
            .retuned(|sheet| sheet.track.link_count = 3 * sheet.track.shoes.len())
            .err()
            .expect("a handful of links wraps no tank");
        assert_eq!(refused[0].check.id, RUNNING_GEAR.id);
        let report = render(&refused);
        assert!(
            report.contains(kind.file()) && report.contains("track.link_count"),
            "{report}"
        );
    }

    /// `kind` built again from its own files with what was read of them edited.
    fn rebuilt(kind: &Kind, edit: impl FnOnce(&mut TankAsset)) -> Result<Kind, Vec<Finding>> {
        let root = crate::assets::asset_root();
        let model = certified(&root, &kind.id().tank, TrioMember::Sim);
        let mut asset = read_asset(&model, kind.version(), &SubstanceRegistry::shipped())?;
        edit(&mut asset);
        let texts = Arc::clone(&kind.0.texts);
        Kind::build(kind.id().clone(), kind.place(), texts, &model, asset)
    }

    /// A volume with the name of a track is refused naming its sheet and the volume: a record looks
    /// its volumes up by name, and would tell a hit on the one as a hit on the other.
    #[test]
    fn a_volume_named_like_a_track_is_refused() {
        let kind = fixture();
        let track = belt_name(Side::Left);
        let refused = rebuilt(kind, |asset| {
            (asset.spec.volumes).insert(track.to_owned(), VolumeSpec::MainArmour);
        })
        .err()
        .expect("two volumes share a name");
        assert_eq!(refused[0].check.id, NAMES.id);
        let report = render(&refused);
        assert!(
            report.contains(kind.file()) && report.contains(track),
            "{report}"
        );
    }

    /// A tank whose gun hangs from a part no peer is sent the angle of is refused naming its sheet:
    /// a kind built past that gate loads, and clients draw its gun off its true line.
    #[test]
    fn a_gun_hung_from_an_unstreamed_part_is_refused() {
        let kind = fixture();
        let gunner = (kind.sheet().gunner.as_ref()).expect("a shipped tank has a gunner");
        let refused = rebuilt(kind, |asset| {
            let yaw = asset.geometry.by_name[&gunner.yaw];
            let wheel = asset.geometry.roadwheels[0].0;
            asset.geometry.nodes[yaw].parent = Some(wheel);
        })
        .err()
        .expect("no peer is sent a road wheel's travel");
        assert_eq!(refused[0].check.id, AIM_CHAIN.id);
        let report = render(&refused);
        assert!(report.contains(kind.file()), "{report}");
    }

    /// Peers whose models of any one shipped kind differ state different digests: a digest that
    /// passes a folder over connects them, and each then drives that tank on its own model.
    /// Fixture: a root holding a stand-in for each model.
    #[test]
    fn the_handshake_reads_every_shipped_model() {
        let root = std::env::temp_dir().join(format!("overmatch-digest-{}", std::process::id()));
        let write = |id: &str, model: &str| {
            let path = member_path(&root, id, TrioMember::Sim);
            std::fs::create_dir_all(path.parent().expect("a file has a folder")).unwrap();
            std::fs::write(path, model).unwrap();
        };
        for id in shipped_tanks() {
            write(id, "model");
        }
        let same = content_digest(&root);
        let changed: Vec<(&str, u64)> = shipped_tanks()
            .map(|id| {
                write(id, "changed");
                let digest = content_digest(&root);
                write(id, "model");
                (id, digest)
            })
            .collect();
        std::fs::remove_dir_all(&root).unwrap();
        for (id, digest) in changed {
            assert_ne!(digest, same, "{id}");
        }
    }

    /// Peers whose copies of any one folder differ, in its name, its sheet, its livery or its model, state
    /// different digests and refuse each other at the handshake; so do peers holding the same bytes split
    /// otherwise. A mutant folding only one folder, or no lengths, connects them.
    #[test]
    fn the_digest_covers_every_part_of_every_kind() {
        // FIXTURE DATA.
        let kinds: [[&[u8]; 4]; 2] = [
            [b"a", b"sheet", b"livery", b"model"],
            [b"b", b"sheet", b"livery", b"model"],
        ];
        let same = digest(kinds.into_iter());
        for kind in 0..kinds.len() {
            for part in 0..4 {
                let mut other = kinds;
                other[kind][part] = b"changed";
                assert_ne!(digest(other.into_iter()), same, "kind {kind}, part {part}");
            }
        }
        let mut shifted = kinds;
        shifted[0] = [b"a", b"sheetl", b"ivery", b"model"];
        assert_ne!(digest(shifted.into_iter()), same);
    }
}
