//! The Garage: the start screen's room, and the tank a player brings to a match, which stands in it,
//! with the shells and the paint they chose for it, and the regions they join in.
//!
//! The choice ([`Garage`]) is the client's alone until it connects, kept between runs in [`FILE`]:
//! whoever changes it leaves the saving to [`plugin`]. The room is the view of it on a client with a
//! window: [`building`] stands the walls and the yard before the doors, [`room`] lights the lamps,
//! [`stand`] sets the picked tank down, [`shade`] darkens the floor under it, [`armour`] shows its
//! plates in its place, [`eye`] looks at it from where the player likes, [`hand`] points and clicks at it for
//! `tank_viewer`, which takes its layers off and tells what its parts are, and [`curve`] makes the screen's
//! colours of what it sees. Of the screen's controls, [`choices`] picks the tank, its variant and its paint,
//! and [`about`] tells what is known of them; the others are the matchmaker's (`net::matchmaking`) and
//! `shell_choice`'s. [`filled`] draws their buttons and [`popover`] closes what they open.
//! The design: `.agents/scratch/garage-room-2026-12-26.md`.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::app::OnAppExitSystems;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::battle_mode::Lineup;
use crate::flow::Flow;
use crate::kind::livery::WornPaint;
use crate::kind::{Kind, KindId};
use crate::spec::TankSpec;
use crate::tank::shell_load::{LoadFault, ShellLoad};

mod about;
mod armour;
mod building;
pub(crate) mod choices;
mod curve;
mod eye;
pub(crate) mod filled;
mod hand;
pub(crate) mod popover;
mod room;
#[cfg(test)]
mod room_tests;
mod shade;
mod stand;
mod yard;

pub(crate) use armour::{spawn_label, spawn_switch};
pub(crate) use eye::{BareRoom, Eye};
#[cfg(test)]
pub(crate) use shade::ShadeMaterial;
pub(crate) use stand::SetDown;
#[cfg(test)]
pub(crate) use yard::{RainMaterial, YardMaterial};

/// The player's file, in the settings directory. It names a tank by folder, since a
/// [`Kind::place`] moves when a folder or a year is added.
pub(crate) const FILE: &str = "garage.ron";

const NOT_FIELDED: &str = "Your saved tank is not in this version.";
const UNREADABLE: &str = "Your saved choices could not be read.";
const NOT_KEPT: &str = "Your choices could not be saved. They hold until you quit.";
const SHELLS_DO_NOT_FIT: &str =
    "Your saved shells no longer fit this tank. It takes its usual load.";
const PAINT_GONE: &str =
    "The paint you picked for this tank is not in this version. It wears its first.";

/// The year the player picked for a tank is gone. `year` is the one they get, which the screen shows
/// nowhere else when the tank has no other.
fn year_not_fielded(year: u16) -> Cow<'static, str> {
    format!("The year you picked for this tank is not in this version. You get the one of {year}.")
        .into()
}

/// The room and the saving of the player's choice, for [`Flow::Lobby`]. Mounted beside
/// `kind::look::plugin`, whose looks the stand shows, by the matchmaking client alone: a direct
/// client's own screen covers the window there (`net::client::install_direct_connect_screen`).
pub(crate) fn plugin(app: &mut App) {
    crate::flow::require(app, "garage");
    app.add_plugins((
        room::plugin,
        building::plugin,
        curve::plugin,
        eye::plugin,
        hand::plugin,
        stand::plugin,
        shade::plugin,
        armour::plugin,
        filled::plugin,
        choices::plugin,
        popover::plugin,
        crate::tank_viewer::plugin,
    ))
    .add_systems(Update, keep.run_if(in_state(Flow::Lobby)))
    .add_systems(OnExit(Flow::Lobby), leave)
    .add_systems(
        Last,
        leave.in_set(OnAppExitSystems).run_if(on_message::<AppExit>),
    );
}

/// Resolution: how long the choice rests before its file is written, once for a run of clicks, a held
/// button or a turn of the wheel. A write waits for the disk and holds the frame up.
const REST: Duration = Duration::from_millis(500);

fn keep(time: Res<Time<Real>>, mut rested: Local<Duration>, mut garage: ResMut<Garage>) {
    *rested = if garage.is_changed() {
        Duration::ZERO
    } else {
        *rested + time.delta()
    };
    if *rested >= REST {
        garage.bypass_change_detection().save();
    }
}

fn leave(mut garage: ResMut<Garage>) {
    garage.save();
}

/// A field this build does not know is skipped, so a newer build's file still names its tank.
#[derive(Serialize, Deserialize)]
struct Written {
    tank: String,
    /// By a tank's folder, as `shells` and `paints` are: a tank of another version keeps all three here
    /// until that version is played again. One left out opens on the first year the lineup lists of it.
    #[serde(default)]
    years: BTreeMap<String, u16>,
    /// One left out takes its usual load.
    #[serde(default)]
    shells: BTreeMap<String, NamedLoad>,
    /// By a paint's name, since its place moves when one is added. One left out wears the first.
    #[serde(default)]
    paints: BTreeMap<String, String>,
    #[serde(default)]
    regions: BTreeSet<String>,
}

/// A [`ShellLoad`] as a file keeps it, each count under its round's key, so it means the same when a
/// sheet lists its rounds in another order.
type NamedLoad = BTreeMap<String, u16>;

/// Holds a tank of the app's [`Lineup`], a load that fits it and a paint of its livery.
#[derive(Resource)]
pub(crate) struct Garage {
    tank: Kind,
    shells: ShellLoad,
    paint: WornPaint,
    /// The year the player last had each tank in, as the file keeps it.
    years: BTreeMap<String, u16>,
    /// The shells they chose for each tank, whatever its year, as the file keeps them.
    chosen: BTreeMap<String, NamedLoad>,
    /// The paint they picked for each tank, whatever its year, as the file keeps it.
    paints: BTreeMap<String, String>,
    /// The locations they ticked to join in, by the Worker's ids; empty where they left it to the pings.
    regions: BTreeSet<String>,
    /// Whether the player has chosen anything since the file was written.
    unsaved: bool,
    /// Where the choice is kept; `None` for a scripted client and without a settings directory.
    file: Option<PathBuf>,
    notice: Option<Cow<'static, str>>,
}

/// What a player picks of a tank: which, in which of its years, and in which of its paints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    Tank,
    Variant,
    Paint,
}

/// To the one before or after of a [`Choice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Previous,
    Next,
}

impl Step {
    /// The place it leads to from `held` among `count`, past either end from the other.
    fn place(self, held: usize, count: usize) -> usize {
        let ahead = match self {
            Step::Previous => count - 1,
            Step::Next => 1,
        };
        (held + ahead) % count
    }
}

/// Why a garage finds what it holds in the lineup.
const HELD: &str = "a garage holds a tank of the lineup";

impl Garage {
    /// The player's last pick, or the lineup's first for a new player. A player whose file cannot be
    /// used gets the first too: they read why ([`Garage::notice`]), and the file stays as it is
    /// until their next pick.
    pub(crate) fn kept(file: Option<PathBuf>, lineup: &Lineup) -> Self {
        let mut garage = Self::of(lineup.deal(0).share());
        let mut unused: Option<&str> = None;
        match file.as_deref().map(last_choice) {
            None | Some(Ok(None)) => {}
            Some(Ok(Some(written))) => {
                garage.years = written.years;
                (garage.chosen, garage.paints) = (written.shells, written.paints);
                garage.regions = written.regions;
                let fielded = |years: &&[Kind]| years[0].id().tank == written.tank;
                match lineup.tanks().find(fielded) {
                    Some(years) => garage.tank = years[0].share(),
                    None => {
                        warn!("garage: {:?} is not in the lineup", written.tank);
                        unused = Some(NOT_FIELDED);
                    }
                }
            }
            Some(Err(fault)) => {
                warn!("garage: {FILE} is not used: {fault}");
                unused = Some(UNREADABLE);
            }
        }
        garage.file = file;
        garage.open(garage.years_of_tank(lineup));
        if let Some(unused) = unused {
            garage.notice = Some(unused.into());
        }
        garage
    }

    /// The tank a scripted client brings: the one its script names ([`crate::kind::KindId`]), so a run
    /// says what it drove.
    pub(crate) fn stated(name: Option<&str>, lineup: &Lineup) -> Result<Self, NotFielded> {
        (lineup.kinds())
            .find(|kind| Some(&*kind.id().to_string()) == name)
            .map(|kind| Self::of(kind.share()))
            .ok_or_else(|| NotFielded {
                named: name.map(str::to_owned),
                lineup: lineup.kinds().map(|kind| kind.id().to_string()).collect(),
            })
    }

    pub(crate) fn of(tank: Kind) -> Self {
        Self {
            shells: ShellLoad::usual(tank.sheet()),
            paint: WornPaint::default(),
            tank,
            years: BTreeMap::new(),
            chosen: BTreeMap::new(),
            paints: BTreeMap::new(),
            regions: BTreeSet::new(),
            unsaved: false,
            file: None,
            notice: None,
        }
    }

    pub(crate) fn tank(&self) -> &Kind {
        &self.tank
    }

    /// What the tank takes along.
    pub(crate) fn shells(&self) -> &ShellLoad {
        &self.shells
    }

    /// What the tank wears.
    pub(crate) fn paint(&self) -> WornPaint {
        self.paint
    }

    /// What went wrong with the player's file, until they choose again. The start screen shows it; a
    /// client on a direct link passes that screen by, and its player reads it in the log.
    pub(crate) fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// The tank in each year the player can bring it in.
    pub(crate) fn years_of_tank<'a>(&self, lineup: &'a Lineup) -> &'a [Kind] {
        let mut tanks = lineup.tanks();
        (tanks.find(|years| years[0].id().tank == self.tank.id().tank)).expect(HELD)
    }

    /// The place of the picked one, and how many there are.
    pub(crate) fn place(&self, choice: Choice, lineup: &Lineup) -> (usize, usize) {
        let (held, count) = match choice {
            Choice::Tank => {
                let mut tanks = lineup.tanks();
                let count = tanks.len();
                let held = tanks.position(|years| years[0].id().tank == self.tank.id().tank);
                (held, count)
            }
            Choice::Variant => {
                let years = self.years_of_tank(lineup);
                let held = years.iter().position(|kind| kind.id() == self.tank.id());
                (held, years.len())
            }
            Choice::Paint => {
                let paints = self.tank.livery().paints().len();
                (Some(usize::from(self.paint.0)), paints)
            }
        };
        (held.expect(HELD), count)
    }

    /// Pick the next `step`'s way: a tank as the player last had it, or another year or paint of the one
    /// they have.
    pub(crate) fn step(&mut self, choice: Choice, step: Step, lineup: &Lineup) {
        let (held, count) = self.place(choice, lineup);
        let next = step.place(held, count);
        match choice {
            Choice::Tank => self.open(lineup.tanks().nth(next).expect(HELD)),
            Choice::Variant => self.pick(&self.years_of_tank(lineup)[next]),
            Choice::Paint => {
                let name = self.tank.livery().paints()[next].name.clone();
                self.paints.insert(self.tank.id().tank.clone(), name);
                self.equip();
            }
        }
        self.unsaved = true;
    }

    /// Bring `tank`, one of the lineup's.
    pub(crate) fn pick(&mut self, tank: &Kind) {
        self.bring(tank);
        self.unsaved = true;
    }

    fn bring(&mut self, tank: &Kind) {
        let KindId { tank: folder, year } = tank.id().clone();
        self.years.insert(folder, year);
        self.tank = tank.share();
        self.equip();
    }

    /// Bring the tank fielded in `years` as the player last had it, in the first of them if they never
    /// did. They read it when that year is gone.
    fn open(&mut self, years: &[Kind]) {
        let last = self.years.get(&years[0].id().tank).copied();
        let kept = (years.iter()).find(|kind| Some(kind.id().year) == last);
        self.bring(kept.unwrap_or(&years[0]));
        // The screen has one line: a tank that is not the one they picked comes before shells that do
        // not fit and a paint that is gone, which the log has too.
        if let (Some(last), None) = (last, kept) {
            warn!("garage: {last} is not a year of {}", self.tank.id());
            self.notice = Some(year_not_fielded(self.tank.id().year));
        }
    }

    /// The shells and the paint the player chose for the tank, or its usual load and first paint: when
    /// they chose none, and when their choice does not fit it, which they are told.
    fn equip(&mut self) {
        let sheet = self.tank.sheet();
        let folder = &self.tank.id().tank;
        let chosen = self.chosen.get(folder);
        (self.shells, self.notice) = match chosen.map(|named| of_names(named, sheet)) {
            None => (ShellLoad::usual(sheet), None),
            Some(Ok(shells)) => (shells, None),
            Some(Err(fault)) => {
                warn!("garage: the shells kept for {}: {fault}", self.tank.id());
                (ShellLoad::usual(sheet), Some(SHELLS_DO_NOT_FIT.into()))
            }
        };
        let picked = self.paints.get(folder);
        self.paint = match picked.map(|name| self.tank.livery().named(name).ok_or(name)) {
            None => WornPaint::default(),
            Some(Ok(worn)) => worn,
            Some(Err(name)) => {
                warn!("garage: {} has no paint {name:?}", self.tank.id());
                self.notice.get_or_insert(PAINT_GONE.into());
                WornPaint::default()
            }
        };
    }

    /// Take `count` shells of the kind `kind`, by its place in the load, or as many as there is room for.
    pub(crate) fn load_shells(&mut self, kind: usize, count: u16) {
        let sheet = self.tank.sheet();
        let count = count.min(self.shells.room(kind, sheet));
        if count == self.shells.counts()[kind] {
            return;
        }
        let shells = (self.shells.with(kind, count, sheet)).expect("there is room for as many");
        let folder = self.tank.id().tank.clone();
        if shells == ShellLoad::usual(sheet) {
            // No choice to outlive a change of the sheet.
            self.chosen.remove(&folder);
        } else {
            self.chosen.insert(folder, names(&shells, sheet));
        }
        (self.shells, self.unsaved, self.notice) = (shells, true, None);
    }

    pub(crate) fn regions(&self) -> &BTreeSet<String> {
        &self.regions
    }

    pub(crate) fn choose_regions(&mut self, regions: BTreeSet<String>) {
        (self.regions, self.unsaved) = (regions, true);
    }

    /// Write the choice to the player's file, if it has changed. A failed write is said once, not
    /// tried again until the next choice.
    fn save(&mut self) {
        if !std::mem::take(&mut self.unsaved) {
            return;
        }
        let written = Written {
            tank: self.tank.id().tank.clone(),
            years: self.years.clone(),
            shells: self.chosen.clone(),
            paints: self.paints.clone(),
            regions: self.regions.clone(),
        };
        if let Err(error) = crate::settings::save(self.file.as_deref(), &written) {
            warn!(
                "garage: {} as it is picked is kept for this run alone: {error}",
                written.tank
            );
            // The pick may have said already that it could not use the shells kept for the tank.
            self.notice.get_or_insert(NOT_KEPT.into());
        }
    }
}

fn names(load: &ShellLoad, sheet: &TankSpec) -> NamedLoad {
    let kinds = sheet.main_gun().stowage().iter();
    kinds
        .map(|stowed| stowed.round.clone())
        .zip(load.counts().iter().copied())
        .collect()
}

/// The load `named` is, if the tank's rounds are the ones it names and its places take them.
fn of_names(named: &NamedLoad, sheet: &TankSpec) -> Result<ShellLoad, LoadFault> {
    let kinds = sheet.main_gun().stowage();
    let counts: Option<Vec<u16>> = (kinds.iter())
        .map(|stowed| named.get(&stowed.round).copied())
        .collect();
    let counts = counts.filter(|counts| counts.len() == named.len());
    ShellLoad::admit(counts.ok_or(LoadFault::OtherKinds)?, sheet)
}

/// What `file` keeps; `None` for a new player, who has none.
fn last_choice(file: &Path) -> Result<Option<Written>, KeptFault> {
    match std::fs::read_to_string(file) {
        Ok(text) => ron::de::from_str(&text).map(Some).map_err(KeptFault::Parse),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(KeptFault::Read(error)),
    }
}

/// Why the player's file says nothing.
#[derive(Debug)]
enum KeptFault {
    Read(std::io::Error),
    Parse(ron::error::SpannedError),
}

impl std::fmt::Display for KeptFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => error.fmt(f),
            Self::Parse(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for KeptFault {}

/// No tank was named, or one the lineup does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NotFielded {
    named: Option<String>,
    lineup: Vec<String>,
}

impl std::fmt::Display for NotFielded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.named {
            Some(id) => write!(f, "tank: {id:?} is not in the lineup")?,
            None => f.write_str("tank: missing")?,
        }
        write!(f, "; name one of {}", self.lineup.join(", "))
    }
}
impl std::error::Error for NotFielded {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ScratchDir;

    /// A player can reach every tank in every year, starts the next run in the one they left, and finds
    /// each tank in the year they last had it in. An arrow that stuck or skipped would hide a tank; a
    /// pick that was not saved would be lost with the run, and a year forgotten with a swap would have
    /// to be picked again each time.
    #[test]
    fn the_arrows_reach_every_kind_and_the_next_start_brings_the_last_pick() {
        let scratch = ScratchDir::new("garage-pick");
        let file = Some(scratch.dir.join(FILE));
        let lineup = Lineup::of_every_shipped_kind();
        let mut garage = Garage::kept(file.clone(), &lineup);
        let holds = |garage: &Garage, kind: &Kind| {
            assert_eq!((garage.tank().id(), garage.notice()), (kind.id(), None));
        };
        holds(&garage, lineup.deal(0));
        for years in lineup.tanks() {
            for kind in years {
                holds(&garage, kind);
                garage.save();
                holds(&Garage::kept(file.clone(), &lineup), kind);
                garage.step(Choice::Variant, Step::Next, &lineup);
            }
            holds(&garage, &years[0]);
            // To the last, which a tank of several years does not open on by itself.
            garage.step(Choice::Variant, Step::Previous, &lineup);
            garage.step(Choice::Tank, Step::Next, &lineup);
        }
        for years in lineup.tanks() {
            holds(&garage, years.last().expect("a tank has a year"));
            garage.step(Choice::Tank, Step::Next, &lineup);
        }
        garage.step(Choice::Tank, Step::Previous, &lineup);
        let last = lineup.tanks().last().expect("a lineup has a tank");
        holds(&garage, last.last().expect("a tank has a year"));
    }

    /// A player whose file cannot be used still starts, reads why, and loses nothing until they pick,
    /// nor the year, the shells and the paint of a tank from another version after it. A start that
    /// stopped, said nothing or wrote over the file would break one of the three. Fixtures: a tank of
    /// no folder, a file cut short, a file that names none.
    #[test]
    fn a_file_that_cannot_be_used_is_said_and_left_until_the_next_pick() {
        let lineup = Lineup::of_every_shipped_kind();
        for (nth, (written, notice)) in [
            (
                "(tank: \"no_such_tank\", years: {\"no_such_tank\": 1}, \
                 shells: {\"no_such_tank\": {\"no_such_round\": 1}}, \
                 paints: {\"no_such_tank\": \"No such paint\"})",
                NOT_FIELDED,
            ),
            ("(tank: ", UNREADABLE),
            ("()", UNREADABLE),
        ]
        .into_iter()
        .enumerate()
        {
            let scratch = ScratchDir::new(&format!("garage-fault-{nth}"));
            std::fs::create_dir_all(&scratch.dir).unwrap();
            let file = scratch.dir.join(FILE);
            std::fs::write(&file, written).unwrap();
            let mut garage = Garage::kept(Some(file.clone()), &lineup);
            assert_eq!(garage.tank().id(), lineup.deal(0).id(), "{written}");
            assert_eq!(garage.notice(), Some(notice), "{written}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), written);
            garage.step(Choice::Tank, Step::Next, &lineup);
            garage.save();
            assert_eq!(garage.notice(), None, "{written}");
            let next_start = Garage::kept(Some(file), &lineup);
            assert_eq!(next_start.tank().id(), garage.tank().id());
            let kept = ron::de::from_str::<Written>(written);
            let (years, shells, paints) = kept
                .map(|kept| (kept.years, kept.shells, kept.paints))
                .unwrap_or_default();
            assert_eq!((&next_start.chosen, &next_start.paints), (&shells, &paints));
            assert!(
                years
                    .iter()
                    .all(|kept| next_start.years.iter().any(|next| next == kept))
            );
        }
    }

    /// A player whose tank is no longer fielded in the year they picked gets it in another and reads
    /// so once, with the year they got; one whose file is older than the years reads nothing. Without a
    /// word they would take the wrong tank out. Fixture: a year no tank has.
    #[test]
    fn a_tank_whose_picked_year_is_gone_comes_in_another_and_it_is_said_once() {
        let lineup = Lineup::of_every_shipped_kind();
        let first = lineup.deal(0).id();
        for (years, notice) in [
            (String::new(), None),
            (
                format!(", years: {{{:?}: 1}}", first.tank),
                Some(year_not_fielded(first.year)),
            ),
        ] {
            let scratch = ScratchDir::new("garage-year");
            std::fs::create_dir_all(&scratch.dir).unwrap();
            let file = scratch.dir.join(FILE);
            std::fs::write(&file, format!("(tank: {:?}{years})", first.tank)).unwrap();
            let mut garage = Garage::kept(Some(file.clone()), &lineup);
            assert_eq!(
                (garage.tank().id(), garage.notice()),
                (first, notice.as_deref())
            );
            garage.load_shells(0, 0);
            garage.save();
            assert_eq!(Garage::kept(Some(file), &lineup).notice(), None);
        }
    }

    /// The shells a player chose for a tank are there again after another tank and after a restart,
    /// and the way back to the usual load is as lasting. Lost with a swap, or written over by the
    /// next tank's, the choice would have to be made before every Battle.
    #[test]
    fn each_tank_keeps_its_shells_through_a_swap_and_a_restart() {
        let scratch = ScratchDir::new("garage-shells");
        let file = Some(scratch.dir.join(FILE));
        let lineup = Lineup::of_every_shipped_kind();
        let mut garage = Garage::kept(file.clone(), &lineup);
        let mut chosen = Vec::new();
        for _ in lineup.tanks() {
            let usual = garage.shells().clone();
            assert_eq!(usual, ShellLoad::usual(garage.tank().sheet()));
            garage.load_shells(0, 0);
            assert_ne!(garage.shells(), &usual);
            chosen.push((garage.tank().id().clone(), garage.shells().clone(), usual));
            garage.step(Choice::Tank, Step::Next, &lineup);
        }
        garage.save();
        let mut next_start = Garage::kept(file.clone(), &lineup);
        for (id, shells, usual) in &chosen {
            assert_eq!(next_start.tank().id(), id);
            assert_eq!((next_start.shells(), next_start.notice()), (shells, None));
            next_start.load_shells(0, usual.counts()[0]);
            next_start.save();
            let kept = Garage::kept(file.clone(), &lineup);
            assert_eq!(kept.shells(), usual, "{id}");
            assert!(
                !kept.chosen.contains_key(&id.tank),
                "{id}: the usual load is no choice"
            );
            next_start.step(Choice::Tank, Step::Next, &lineup);
        }
    }

    /// A player reaches every paint of a tank, finds each tank in the paint they last gave it after a
    /// swap and a restart, and reads so when that paint is gone, until they pick another. An arrow that
    /// skipped would hide a paint, and one kept by its place would turn into another when a paint is
    /// added. Fixture: a name no paint has.
    #[test]
    fn each_tank_keeps_its_paint_by_name_and_a_paint_that_is_gone_is_said() {
        let scratch = ScratchDir::new("garage-paint");
        let file = Some(scratch.dir.join(FILE));
        let lineup = Lineup::of_every_shipped_kind();
        let choice = |years: &&[Kind]| years[0].livery().paints().len() > 1;
        let tank = &(lineup.tanks().find(choice)).expect("a tank with a choice of paint")[0];
        let mut garage = Garage::kept(file.clone(), &lineup);
        garage.pick(tank);
        let paints = tank.livery().paints();
        for nth in (1..paints.len()).chain([0]) {
            garage.step(Choice::Paint, Step::Next, &lineup);
            assert_eq!(usize::from(garage.paint().0), nth);
        }
        garage.step(Choice::Paint, Step::Previous, &lineup);
        let last = garage.paint();
        assert_eq!(usize::from(last.0), paints.len() - 1);
        garage.step(Choice::Tank, Step::Next, &lineup);
        assert_eq!(garage.paint(), WornPaint::default(), "another tank's own");
        garage.step(Choice::Tank, Step::Previous, &lineup);
        garage.save();
        let mut kept = Garage::kept(file.clone(), &lineup);
        assert_eq!((kept.paint(), kept.notice()), (last, None));

        let folder = tank.id().tank.clone();
        assert_eq!(kept.paints[&folder], paints[usize::from(last.0)].name);
        kept.paints.insert(folder, "No such paint".into());
        kept.unsaved = true;
        kept.save();
        let mut gone = Garage::kept(file, &lineup);
        assert_eq!(
            (gone.paint(), gone.notice()),
            (WornPaint::default(), Some(PAINT_GONE))
        );
        gone.step(Choice::Paint, Step::Next, &lineup);
        assert_eq!((gone.paint(), gone.notice()), (WornPaint(1), None));
    }

    /// The regions a player ticked are there at the next start, or ticking them would be a chore each time.
    /// Fixture: a region.
    #[test]
    fn the_regions_a_player_ticked_outlive_the_run() {
        let scratch = ScratchDir::new("garage-regions");
        let file = Some(scratch.dir.join(FILE));
        let lineup = Lineup::of_every_shipped_kind();
        let regions = BTreeSet::from(["Frankfurt".to_owned()]);
        let mut garage = Garage::kept(file.clone(), &lineup);
        garage.choose_regions(regions.clone());
        garage.save();
        assert_eq!(Garage::kept(file, &lineup).regions(), &regions);
    }

    /// A choice that will not outlive the run is said on the screen; from the log alone, the player
    /// would learn it at the next start.
    #[test]
    fn a_choice_that_cannot_be_saved_is_said() {
        // It has no file, as without a settings directory.
        let mut garage = Garage::of(crate::kind::fixture().share());
        garage.load_shells(0, 0);
        garage.save();
        assert_eq!(garage.notice(), Some(NOT_KEPT));
    }

    /// Kept shells that no longer fit their tank give way to its usual load, and the player reads so
    /// each time they pick that tank, until they choose again; what they chose for another tank
    /// stays. A load trimmed or replaced without a word would send them out with shells they did not
    /// choose. Fixtures: more shells than any tank has places, a round that is not the tank's.
    #[test]
    fn shells_that_no_longer_fit_give_way_to_the_usual_ones_and_it_is_said() {
        let lineup = Lineup::of_every_shipped_kind();
        let [first, other] = [0, 1].map(|nth| lineup.deal(nth).share());
        let with = |tank: &Kind, round: &str, count| {
            let mut named = names(&ShellLoad::usual(tank.sheet()), tank.sheet());
            named.insert(round.to_owned(), count);
            named
        };
        let round = |tank: &Kind| tank.sheet().main_gun().stowage()[0].round.clone();
        let kept = with(&other, &round(&other), 1);
        let misfits = [(round(&first), u16::MAX), ("no_such_round".into(), 1)];
        for (nth, (round, count)) in misfits.into_iter().enumerate() {
            let scratch = ScratchDir::new(&format!("garage-misfit-{nth}"));
            let file = scratch.dir.join(FILE);
            let written = Written {
                tank: first.id().tank.clone(),
                years: BTreeMap::new(),
                shells: BTreeMap::from([
                    (first.id().tank.clone(), with(&first, &round, count)),
                    (other.id().tank.clone(), kept.clone()),
                ]),
                paints: BTreeMap::new(),
                regions: BTreeSet::new(),
            };
            crate::settings::save(Some(&file), &written).unwrap();
            let mut garage = Garage::kept(Some(file.clone()), &lineup);
            for _ in 0..2 {
                assert_eq!(garage.notice(), Some(SHELLS_DO_NOT_FIT));
                assert_eq!(garage.shells(), &ShellLoad::usual(first.sheet()));
                garage.pick(&other);
                assert_eq!((garage.shells().counts()[0], garage.notice()), (1, None));
                garage.pick(&first);
            }
            garage.load_shells(0, 0);
            garage.save();
            assert_eq!(garage.notice(), None);
            assert_eq!(Garage::kept(Some(file), &lineup).shells(), garage.shells());
        }
    }
}
