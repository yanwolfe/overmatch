//! The construction ledger, about the game's environment destruction (game state only): one globally
//! visible entity per Battle whose component lists every change the authority made to every
//! construction in that Battle's world (`net::world_reset` replaces it at the next Battle)
//! ([`Entry`]: wear, dust, a crushed chunk, a hole or a crack, with its construction's ordinal and
//! tick), replicated as diffs — a client whose acknowledged ledger is within the history the authority
//! retains ([`Ledger`]'s `HISTORY_LEN`) receives only the entries past it, one further behind and
//! a late joiner the whole list as a snapshot. A client copies it into its [`Record`], from
//! which `construction::breakage` derives the colliders and `construction::view` the drawn constructions: the
//! fates, cracks, swaps and holes the clients derive are the authority's, entry for entry. A construction's
//! index is its `MapInstance.ordinal` (bound into the map digest the handshake compares); a chunk's
//! and a joint's are the bake's, read from the same construction file on both ends, and whether a
//! seam foot stands is its site's ([`crate::construction::breakage::RecordJoint`]).
//!
//! A fallen group rides its own carrier (`debris_stress::Carrier`), its chunks on it once.

use super::view_clock::ViewClock;
use crate::debris::PresentationClock;
use bevy::ecs::error::Result;
use bevy::prelude::*;
use bevy_replicon::prelude::{DiffIndex, Diffable, EntityCommandsDiffExt};
use lightyear::prelude::*;
use serde::{Deserialize, Serialize};

use super::world_reset::AuthorityWorld;
use crate::construction::breakage::{
    AdmittedPiece, Breakage, Entry, EntryError, LawSet, Piece, PieceError, Record, ReplicaSet,
};
use crate::world::{CurrentWorld, WorldGeneration};
use std::collections::HashMap;

/// Every change in this world, in authority order. Appended only through replicon's diff path.
#[derive(Component, Serialize, Deserialize, Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Ledger {
    pub(crate) entries: Vec<Entry>,
    /// A replica's first refused diff. Never on the wire: a whole copy arrives unrefused.
    #[serde(skip)]
    misplaced: Option<Misplaced>,
}

impl Ledger {
    /// The first diff this replica refused, for `receive_ledger` to refuse the match on.
    pub(super) fn misplaced(&self) -> Option<Misplaced> {
        self.misplaced
    }
}

/// A whole list, as a late joiner's copy arrives: unrefused.
#[cfg(test)]
impl From<Vec<Entry>> for Ledger {
    fn from(entries: Vec<Entry>) -> Self {
        Self {
            entries,
            misplaced: None,
        }
    }
}

/// One appended entry and the ledger position it lands at. Replicon places a diff by a wrapping
/// `u16` index, under which a delayed message can stand in for the diff one index cycle later
/// (`net::ledger_wire`); the position tells them apart.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Appended {
    pub(crate) at: u32,
    pub(crate) entry: Entry,
}

/// A diff for position `at` reached a replica holding `held` entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Misplaced {
    at: u32,
    held: usize,
}

impl std::fmt::Display for Misplaced {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ledger entry for position {} reached a ledger of {} entries",
            self.at, self.held
        )
    }
}

impl Diffable for Ledger {
    type Diff = Appended;
    /// Resolution: the entries the authority retains for a client still behind. A client further
    /// behind gets the whole ledger once, the deliberate outcome for that case. A longer history
    /// costs authority memory, 36 B a diff (DERIVED from `Appended`'s layout), 1.2 MB at this
    /// length, the longest the wrapping diff index allows. It costs bytes only to a client with
    /// most of the ledger past its cursor, whose run of diffs adds each entry's position (up to
    /// 3 B below 2097152 entries) and can outweigh the whole copy. The largest tick of the
    /// 30-tank match recipe, six houses breaking at once, appended 4224 entries (MEASURED, send
    /// census 2026-11-11), so this holds seven such ticks.
    const HISTORY_LEN: usize = DiffIndex::MAX_NEWER_DISTANCE as usize;

    /// Appends at the end only. A replica keeps its first diff for any other position and takes
    /// nothing after it; on the authority, which numbers each diff from its own length
    /// (`publish_record`), the error is a broken invariant and the failing command panics.
    fn apply_diff(&mut self, appended: &Appended) -> Result<()> {
        let held = self.entries.len();
        if self.misplaced.is_none() && appended.at as usize == held {
            self.entries.push(appended.entry);
            return Ok(());
        }
        let misplaced = *self.misplaced.get_or_insert(Misplaced {
            at: appended.at,
            held,
        });
        Err(misplaced.to_string().into())
    }
}

pub(super) fn install_server(app: &mut App) {
    super::world_reset::register_constructor(app, spawn_ledger);
    app.add_systems(
        FixedPostUpdate,
        publish_record
            .after(LawSet)
            .in_set(crate::state::SimPhase::Publish),
    );
}

pub(super) fn install_client(app: &mut App) {
    app.init_resource::<CurrentWorld>()
        .insert_resource(PresentationClock::Waiting)
        .add_message::<ConstructionRefusal>()
        .add_message::<super::matchmaking::ServerGone>()
        .add_systems(
            Update,
            (
                publish_presentation_clock,
                receive_ledger,
                receive_pieces,
                refuse_duplicate_owners,
                refuse_peer_record,
            )
                .chain()
                .before(super::client::RefusalHandling)
                .before(ReplicaSet),
        );
}

fn publish_presentation_clock(
    cursor: Option<Res<ViewClock>>,
    mut clock: ResMut<PresentationClock>,
) {
    *clock = match cursor.and_then(|clock| clock.now()) {
        Some(timeline) => PresentationClock::At {
            tick: timeline.tick().0,
            overstep: f64::from(timeline.overstep().to_f32()),
        },
        None => PresentationClock::Waiting,
    };
}

fn spawn_ledger(world: &mut World) {
    let generation = world.resource::<AuthorityWorld>().0;
    world.spawn((
        Name::new("Ledger"),
        Ledger::default(),
        generation,
        Replicate::to_clients(NetworkTarget::All),
    ));
}

/// Authority: every record entry past the ledger's length becomes a diff for the position it
/// lands at.
fn publish_record(
    stages: Option<Res<crate::cost::stages::Stages>>,
    record: Res<Record>,
    ledgers: Query<(Entity, &Ledger)>,
    mut commands: Commands,
) {
    let _publish =
        crate::cost::stages::Stages::start(stages.as_deref(), crate::cost::stages::Stage::Publish);
    let (entity, ledger) = ledgers.single().expect(
        "authority startup spawns exactly one construction ledger before publishing construction changes",
    );
    let published = ledger.entries.len();
    let fresh = record.entries.get(published..).expect(
        "the authority's construction record only grows: the laws extend it and nothing on the authority \
         removes an entry",
    );
    for (at, entry) in (published..).zip(fresh) {
        let at = u32::try_from(at)
            .expect("a Battle's construction record holds fewer than 2^32 entries");
        commands
            .entity(entity)
            .apply_diff::<Ledger>(Appended { at, entry: *entry });
    }
}

/// Replica: admit the selected world's new entries as one batch before mutating its record.
/// Another ledger identity replaces the record and advances its generation. Within one identity
/// the authority only appends; duplicates, shrinking and malformed entries refuse the match, as
/// does a misplaced diff on the selected world's ledger or a later one.
fn receive_ledger(
    ledgers: Query<(Entity, Ref<Ledger>, Option<&WorldGeneration>)>,
    generation: Res<CurrentWorld>,
    constructions: Query<&Breakage, Without<Piece>>,
    mut copied: Local<(Option<Entity>, usize)>,
    mut record: ResMut<Record>,
    mut refused: MessageWriter<ConstructionRefusal>,
) {
    if ledgers.iter().any(|(_, _, belongs)| belongs.is_none()) {
        refused.write(ConstructionRefusal::UntaggedLedger);
        return;
    }
    // Before selection: a later world's whole copy would clear its replica's refusal unseen. A
    // retired world's ledger feeds no record, so its refusal is dropped.
    let live =
        |belongs: &WorldGeneration| generation.0.is_none_or(|selected| belongs.0 >= selected.0);
    if let Some(misplaced) = ledgers
        .iter()
        .filter(|(_, _, belongs)| belongs.is_some_and(live))
        .find_map(|(_, replica, _)| replica.misplaced())
    {
        refused.write(ConstructionRefusal::MisplacedEntry(misplaced));
        return;
    }
    let mut current = ledgers
        .iter()
        .filter(|(_, _, belongs)| belongs.copied() == generation.0);
    let (ledger, replica, _) = match current.next() {
        Some(ledger) => ledger,
        // Before the first snapshot, or between links, no authority ledger has arrived yet.
        None => return,
    };
    if current.next().is_some() {
        refused.write(ConstructionRefusal::DuplicateLedgers);
        return;
    }
    let replaced = copied.0 != Some(ledger);
    let from = if replaced { 0 } else { copied.1 };
    let Some(fresh) = replica.entries.get(from..) else {
        refused.write(ConstructionRefusal::ShrunkLedger {
            copied: from,
            received: replica.entries.len(),
        });
        return;
    };
    if !replaced && replica.is_changed() && replica.entries[..from] != record.entries {
        refused.write(ConstructionRefusal::RewrittenLedger);
        return;
    }
    if !replaced && fresh.is_empty() {
        return;
    }
    let sites: HashMap<u16, &Breakage> = constructions
        .iter()
        .map(|breakage| (breakage.construction, breakage))
        .collect();
    let admitted = fresh
        .iter()
        .map(|entry| entry.admitted(|ordinal| sites.get(&ordinal).copied()))
        .collect::<std::result::Result<Vec<_>, _>>();
    let admitted = match admitted {
        Ok(entries) => entries,
        Err(error) => {
            refused.write(ConstructionRefusal::Entry(error));
            return;
        }
    };
    if replaced {
        record.entries.clear();
        record.generation = record.generation.wrapping_add(1);
    }
    record.entries.extend(admitted);
    *copied = (Some(ledger), replica.entries.len());
}

#[derive(Message, Debug, Clone, PartialEq)]
pub(super) enum ConstructionRefusal {
    DuplicateLedgers,
    UntaggedLedger,
    UntaggedPiece,
    RewrittenLedger,
    MisplacedEntry(Misplaced),
    ShrunkLedger { copied: usize, received: usize },
    Entry(EntryError),
    Piece(PieceError),
}

impl std::fmt::Display for ConstructionRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Server construction stream refused: ")?;
        match self {
            Self::RewrittenLedger => f.write_str("ledger rewrote previously admitted entries"),
            Self::MisplacedEntry(misplaced) => misplaced.fmt(f),
            Self::UntaggedLedger => f.write_str("ledger has no world generation"),
            Self::UntaggedPiece => f.write_str("piece has no world generation"),
            Self::DuplicateLedgers => f.write_str("multiple ledgers for the selected world"),
            Self::ShrunkLedger { copied, received } => {
                write!(f, "ledger shrank from {copied} to {received} entries")
            }
            Self::Entry(error) => error.fmt(f),
            Self::Piece(error) => error.fmt(f),
        }
    }
}

/// A selected CurrentWorld has all its map owners standing. Only a piece of a different generation
/// waits; a missing ordinal in the selected map is malformed peer input.
fn receive_pieces(
    pieces: Query<
        (
            Entity,
            &Piece,
            Option<&WorldGeneration>,
            Option<&AdmittedPiece>,
        ),
        Or<(
            Changed<Piece>,
            Changed<WorldGeneration>,
            Without<AdmittedPiece>,
        )>,
    >,
    generation: Res<CurrentWorld>,
    constructions: Query<(Entity, &Breakage), Without<Piece>>,
    mut refused: MessageWriter<ConstructionRefusal>,
    mut commands: Commands,
) {
    for (entity, piece, belongs, admitted) in &pieces {
        let Some(belongs) = belongs else {
            refused.write(ConstructionRefusal::UntaggedPiece);
            commands.entity(entity).despawn();
            continue;
        };
        if Some(*belongs) != generation.0 {
            continue;
        }
        let selected = constructions
            .iter()
            .find(|(_, b)| b.construction == piece.construction);
        let result = match admitted {
            Some(admitted) => match selected {
                Some((root, _)) if root == admitted.construction => {
                    admitted.admits_update(piece).map(|()| None)
                }
                _ => Err(PieceError::Changed(piece.construction)),
            },
            None => piece.admitted(selected).map(Some),
        };
        match result {
            Ok(Some(admitted)) => {
                commands.entity(entity).insert(admitted);
            }
            Ok(None) => {}
            Err(error) => {
                refused.write(ConstructionRefusal::Piece(error));
                // Flush before ReplicaSet and the view: a malformed carrier must never be indexed.
                commands.entity(entity).despawn();
            }
        }
    }
}

/// Same-birth owners cannot claim the same chunk. Parent/child generations may overlap in
/// arrival time; their distinct birth ticks are resolved by the presentation handover.
fn refuse_duplicate_owners(
    pieces: Query<(Entity, &Piece, &AdmittedPiece, &WorldGeneration)>,
    generation: Res<CurrentWorld>,
    mut refused: MessageWriter<ConstructionRefusal>,
    mut commands: Commands,
) {
    let mut owners = std::collections::BTreeMap::new();
    for (entity, piece, admitted, belongs) in &pieces {
        if Some(*belongs) != generation.0 {
            continue;
        }
        for &chunk in &admitted.chunks {
            if owners
                .insert((admitted.construction, piece.born, chunk), entity)
                .is_some()
            {
                refused.write(ConstructionRefusal::Piece(PieceError::DuplicateOwnership {
                    construction: piece.construction,
                    chunk,
                    born: piece.born,
                }));
                commands.entity(entity).despawn();
                return;
            }
        }
    }
}

/// The ordinary match-close path removes the link, stops reconnecting and shows this cause.
fn refuse_peer_record(
    mut refused: MessageReader<ConstructionRefusal>,
    mut gone: MessageWriter<super::matchmaking::ServerGone>,
) {
    if let Some(refusal) = refused.read().next() {
        warn!("client: {refusal}");
        gone.write(super::matchmaking::ServerGone::Construction(
            refusal.clone(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construction::breakage::{Event, Lay, RecordJoint, Recorded, Site};
    use crate::construction::hole::Hole;
    use lightyear::prelude::client::NetcodeClient;

    fn entry(event: Event, tick: u32) -> Entry {
        Entry {
            construction: 1,
            event,
            tick,
        }
    }

    /// A replica's receive edge with the shipped house placed as construction 1 (fixture ordinal).
    fn replica() -> App {
        replica_with(Breakage::new(
            crate::construction::tests::shipped_house(),
            1,
        ))
    }

    /// A replica's receive edge with `site` placed.
    fn replica_with(site: Breakage) -> App {
        let mut app = App::new();
        app.init_resource::<Record>();
        install_client(&mut app);
        app.world_mut().spawn(site);
        app
    }

    fn admitted_ledger() -> (App, Entity, Record) {
        let mut app = replica();
        let ledger = app
            .world_mut()
            .spawn((
                Ledger::from(vec![entry(Event::Wear(0), 3)]),
                WorldGeneration::default(),
            ))
            .id();
        app.update();
        let before = app.world().resource::<Record>().clone();
        (app, ledger, before)
    }

    /// A peer ledger without world identity must close the match and preserve admitted state,
    /// even when another, correctly tagged ledger is present.
    #[test]
    fn an_untagged_peer_ledger_is_visibly_refused() {
        let (mut app, _, before) = admitted_ledger();
        app.world_mut().spawn(Ledger::default());
        app.update();
        assert_eq!(*app.world().resource::<Record>(), before);
        assert_refused(&mut app, ConstructionRefusal::UntaggedLedger);
    }

    /// A malformed entry refuses the entire batch visibly, preserving the previous admitted
    /// record. Accepting surrounding entries would leave the player's destruction record incomplete.
    /// A seam foot is admitted where the construction's site built one and only there, so the record
    /// a replica derives from names no joint its site lacks. Fixture: the shipped house on level
    /// ground for a foot its site did not build, the footed wall on its slope for one it did.
    /// Mutants: the gate reading the kind's level ground; the gate refusing every seam foot; a chunk of
    /// wood admitted as crushed, whose rubble is none; a level over all its rubble can stand to let in.
    #[test]
    fn a_peer_entry_the_map_cannot_hold_is_refused_at_receipt() {
        let (kind, grid, pose) = crate::construction::tests::footed_wall();
        let footed = Breakage::sited(kind, 1, Site::Terrain(&grid, pose))
            .expect(crate::construction::breakage::FIXTURE_FOOTS);
        let (_, foot) = (footed.live.structure.seam_footed().next())
            .expect("the slope foots the upper course on seam feet");
        let built = entry(
            Event::Separate(RecordJoint(footed.live.structure.wire(foot))),
            3,
        );
        let mut app = replica_with(footed);
        app.world_mut()
            .spawn((Ledger::from(vec![built]), WorldGeneration::default()));
        app.update();
        assert_eq!(
            app.world().resource::<Record>().entries,
            [built],
            "a seam foot its site built reaches the record"
        );
        let (unbuilt, chunk, wood) = {
            let mut app = replica();
            let mut sites = app.world_mut().query::<&Breakage>();
            let site = sites.iter(app.world()).next().unwrap();
            let layout = &site.kind.layout;
            let wood = (0..layout.chunks.len())
                .find(|&c| !layout.laid_of_units(c))
                .expect("fixture: a chunk of timber");
            let (unbuilt, chunk) = (0..layout.record_joints())
                .map(|w| RecordJoint(u16::try_from(w).unwrap()))
                .find_map(|w| match layout.recorded(w) {
                    Recorded::Foot(c) if site.live.structure.foot(c).is_none() => Some((w, c)),
                    _ => None,
                })
                .expect("fixture: a chunk whose site built no seam foot");
            (unbuilt, chunk, u16::try_from(wood).unwrap())
        };
        let max = RecordJoint(u16::MAX);
        let lay = Lay::of(Vec3::ZERO, Quat::IDENTITY);
        let [level, over_all] = [0.0, 1e3].map(crate::fill::Level::of);
        let unturned = Lay::of(Vec3::ZERO, Quat::from_vec4(Vec4::ZERO));
        // Fixture: a hole with no length, which has no axis to open along.
        let point = Hole {
            from: [0; 3],
            way: [0, 0, i16::MAX],
            long: 0,
            front: 50,
            back: 50,
            speed: 0,
            burst: false,
        };
        for (bad, error) in [
            (
                Entry {
                    construction: 7,
                    ..entry(Event::Wear(0), 4)
                },
                EntryError::UnknownConstruction(7),
            ),
            (
                entry(Event::Dust(u16::MAX, [0; 3]), 5),
                EntryError::OutsideLayout(1, Event::Dust(u16::MAX, [0; 3])),
            ),
            (
                entry(Event::Crushed(u16::MAX, lay, level), 5),
                EntryError::OutsideLayout(1, Event::Crushed(u16::MAX, lay, level)),
            ),
            (entry(Event::Hole(0, point), 5), EntryError::NoOpening(1, 0)),
            (
                entry(Event::Crushed(wood, lay, level), 5),
                EntryError::NoUnits(1, wood),
            ),
            (
                entry(Event::Crushed(0, unturned, level), 5),
                EntryError::NoTurn(1, 0),
            ),
            (
                entry(Event::Crushed(0, lay, over_all), 5),
                EntryError::NoPour(1, 0),
            ),
            (
                entry(Event::Crack(max), 6),
                EntryError::OutsideLayout(1, Event::Crack(max)),
            ),
            (
                entry(Event::Separate(max), 6),
                EntryError::OutsideLayout(1, Event::Separate(max)),
            ),
            (
                entry(Event::Separate(unbuilt), 6),
                EntryError::NoSeamFoot(1, chunk),
            ),
            (
                entry(Event::Wear(u16::MAX), 7),
                EntryError::OutsideLayout(1, Event::Wear(u16::MAX)),
            ),
        ] {
            let (mut app, ledger, before) = admitted_ledger();
            app.world_mut()
                .get_mut::<Ledger>(ledger)
                .unwrap()
                .entries
                .extend([
                    entry(Event::Crack(RecordJoint(2)), 4),
                    bad,
                    entry(Event::Dust(0, [0; 3]), 9),
                ]);
            app.update();
            assert_eq!(
                *app.world().resource::<Record>(),
                before,
                "the whole malformed batch is refused"
            );
            assert_refused(&mut app, ConstructionRefusal::Entry(error));
        }
    }

    /// THE RECORD IS THE LEDGER, ENTRY FOR ENTRY, AND ANOTHER LEDGER REPLACES IT: a link's ledger
    /// growing by diff reaches the record in order; the next link's ledger (a new entity, shorter)
    /// replaces the record and moves its generation, so every construction derived from the old one
    /// stands whole again before the new one applies. A replica that appended the new ledger to
    /// the old record would keep a previous server's holes.
    #[test]
    fn the_record_follows_the_ledger_and_another_ledger_replaces_it() {
        let mut app = replica();
        let first = app
            .world_mut()
            .spawn((
                Ledger::from(vec![entry(Event::Wear(0), 3)]),
                WorldGeneration::default(),
            ))
            .id();
        app.update();
        app.world_mut()
            .get_mut::<Ledger>(first)
            .unwrap()
            .apply_diff(&Appended {
                at: 1,
                entry: entry(Event::Dust(4, [0; 3]), 5),
            })
            .unwrap();
        app.update();
        let record = app.world().resource::<Record>().clone();
        assert_eq!(
            record.entries,
            vec![entry(Event::Wear(0), 3), entry(Event::Dust(4, [0; 3]), 5)]
        );
        let generation = record.generation;
        app.world_mut().entity_mut(first).despawn();
        app.world_mut().spawn((
            Ledger::from(vec![entry(Event::Crack(RecordJoint(2)), 9)]),
            WorldGeneration::default(),
        ));
        app.update();
        let record = app.world().resource::<Record>();
        assert_eq!(record.entries, vec![entry(Event::Crack(RecordJoint(2)), 9)]);
        assert_ne!(record.generation, generation);
    }

    /// A DIFF FOR ANOTHER POSITION CLOSES THE MATCH AND ADMITS NOTHING: a replica handed an entry
    /// for a position other than its ledger's end refuses it and every diff after it, and the
    /// match closes naming the cause. A replica appending it would derive constructions from an
    /// entry the authority put elsewhere, the outcome of a delayed message past an index cycle
    /// (`net::ledger_wire`). Fixture: an admitted one-entry ledger handed position 0 again.
    #[test]
    fn a_misplaced_peer_entry_is_visibly_refused() {
        let (mut app, ledger, before) = admitted_ledger();
        let mut replica = app.world_mut().get_mut::<Ledger>(ledger).unwrap();
        for at in [0, 1] {
            let appended = Appended {
                at,
                entry: entry(Event::Dust(4, [0; 3]), 5),
            };
            assert!(replica.apply_diff(&appended).is_err(), "position {at}");
        }
        assert_eq!(replica.entries, before.entries, "nothing is appended");
        app.update();
        assert_eq!(*app.world().resource::<Record>(), before);
        assert_refused(
            &mut app,
            ConstructionRefusal::MisplacedEntry(Misplaced { at: 0, held: 1 }),
        );
    }

    /// A REFUSAL ON A LATER WORLD'S LEDGER CLOSES THE MATCH: a misplaced diff on the next Battle's
    /// ledger, before world selection reaches it, refuses at once; that ledger's later whole copy,
    /// which clears the replica's refusal, and the selection of its world change nothing. A
    /// replica checking only the selected ledger would play on after the refusal. Fixture: world
    /// 1 selected, the refusal on world 2's empty ledger.
    #[test]
    fn a_refusal_on_a_later_worlds_ledger_closes_the_match() {
        let mut app = replica();
        app.world_mut().resource_mut::<CurrentWorld>().0 = Some(WorldGeneration(1));
        let later = app
            .world_mut()
            .spawn((Ledger::default(), WorldGeneration(2)))
            .id();
        let stale = Appended {
            at: 3,
            entry: entry(Event::Wear(0), 3),
        };
        let mut ledger = app.world_mut().get_mut::<Ledger>(later).unwrap();
        assert!(ledger.apply_diff(&stale).is_err());
        app.update();
        *app.world_mut().get_mut::<Ledger>(later).unwrap() =
            Ledger::from(vec![entry(Event::Wear(0), 3)]);
        app.world_mut().resource_mut::<CurrentWorld>().0 = Some(WorldGeneration(2));
        app.update();
        assert_refused(
            &mut app,
            ConstructionRefusal::MisplacedEntry(Misplaced { at: 3, held: 0 }),
        );
    }

    /// THE AUTHORITY'S LEDGER IS ITS RECORD, EACH DIFF NAMING ITS POSITION: publication numbers
    /// every new entry from the ledger's length, tick after tick. A diff numbered from anywhere
    /// else fails its own append on the authority, a panic. Fixture: three entries, then two.
    #[test]
    fn publication_numbers_each_entry_from_the_ledgers_length() {
        let mut app = App::new();
        app.init_resource::<Record>()
            .init_resource::<bevy_replicon::shared::replication::storage::ReplicationStorage>()
            .add_systems(Update, publish_record);
        let ledger = app.world_mut().spawn(Ledger::default()).id();
        for batch in [0..3, 3..5] {
            app.world_mut()
                .resource_mut::<Record>()
                .entries
                .extend(batch.map(|n| entry(Event::Wear(n), u32::from(n))));
            app.update();
            assert_eq!(
                app.world().get::<Ledger>(ledger).unwrap().entries,
                app.world().resource::<Record>().entries
            );
        }
    }

    /// Authority publication cannot silently stop without its startup singleton. A mutant that
    /// returns on a missing ledger would leave every client's constructions standing unseen.
    #[test]
    #[should_panic(expected = "authority startup spawns exactly one construction ledger")]
    fn publishing_without_the_startup_ledger_is_a_bug() {
        let mut app = App::new();
        app.init_resource::<CurrentWorld>()
            .init_resource::<Record>()
            .add_systems(Update, publish_record);
        app.update();
    }

    /// Peer-controlled ledger cardinality must close the match, never panic or skip silently.
    #[test]
    fn duplicate_active_ledgers_are_visibly_refused() {
        let mut app = replica();
        for _ in 0..2 {
            app.world_mut()
                .spawn((Ledger::default(), WorldGeneration::default()));
        }
        app.update();
        assert_refused(&mut app, ConstructionRefusal::DuplicateLedgers);
        assert!(app.world().resource::<Record>().entries.is_empty());
    }

    /// A peer cannot replace its append-only ledger with a shorter same-identity snapshot.
    #[test]
    fn a_shrinking_peer_ledger_is_visibly_refused() {
        let (mut app, ledger, before) = admitted_ledger();
        app.world_mut()
            .get_mut::<Ledger>(ledger)
            .unwrap()
            .entries
            .clear();
        app.update();
        assert_eq!(*app.world().resource::<Record>(), before);
        assert_refused(
            &mut app,
            ConstructionRefusal::ShrunkLedger {
                copied: 1,
                received: 0,
            },
        );
    }

    /// Append-only admission also refuses a snapshot rewriting its admitted prefix, even when
    /// the replacement event is individually valid. Otherwise the record silently diverges.
    #[test]
    fn a_peer_cannot_rewrite_previously_admitted_entries() {
        for event in [Event::Dust(0, [0; 3]), Event::Dust(u16::MAX, [0; 3])] {
            let (mut app, ledger, before) = admitted_ledger();
            app.world_mut().get_mut::<Ledger>(ledger).unwrap().entries[0] = entry(event, 3);
            app.update();
            assert_eq!(*app.world().resource::<Record>(), before);
            assert_refused(&mut app, ConstructionRefusal::RewrittenLedger);
        }
    }

    /// Peer descriptors are checked before a pose or view exists; neither bad indices nor unknown
    /// ordinals may reach the view. A future generation waits only until its map is selected.
    #[test]
    fn invalid_piece_descriptors_are_refused_at_the_selected_map_edge() {
        for (ordinal, chunks, error) in [
            (1, vec![u16::MAX], PieceError::OutsideLayout(1, u16::MAX)),
            (7, vec![0], PieceError::UnknownConstruction(7)),
            (1, vec![], PieceError::Empty(1)),
            (1, vec![0, 0], PieceError::Unordered(1)),
            (1, vec![1, 0], PieceError::Unordered(1)),
        ] {
            let mut app = replica();
            let piece = app
                .world_mut()
                .spawn((
                    Piece {
                        construction: ordinal,
                        chunks,
                        born: 0,
                        retired: None,
                    },
                    WorldGeneration(2),
                ))
                .id();
            app.update();
            assert!(app.world().get::<AdmittedPiece>(piece).is_none());
            assert!(
                app.world()
                    .resource::<Messages<super::super::matchmaking::ServerGone>>()
                    .is_empty()
            );
            app.world_mut().resource_mut::<CurrentWorld>().0 = Some(WorldGeneration(2));
            app.update();
            assert!(
                app.world().get_entity(piece).is_err(),
                "the malformed carrier cannot reach presentation"
            );
            assert_refused(&mut app, ConstructionRefusal::Piece(error));
        }
    }

    /// Only retirement changes on an admitted carrier. Mutating its identity would invalidate the
    /// checked mesh while show_pieces still reads the descriptor's group.
    #[test]
    fn an_admitted_piece_accepts_retirement_and_refuses_group_mutation() {
        let mut app = replica();
        let piece = app
            .world_mut()
            .spawn((
                Piece {
                    construction: 1,
                    chunks: vec![0],
                    born: 3,
                    retired: None,
                },
                WorldGeneration::default(),
            ))
            .id();
        app.update();
        assert!(app.world().get::<AdmittedPiece>(piece).is_some());
        app.world_mut().get_mut::<Piece>(piece).unwrap().retired = Some(5);
        app.update();
        assert!(app.world().get::<AdmittedPiece>(piece).is_some());
        app.world_mut().get_mut::<Piece>(piece).unwrap().chunks = vec![u16::MAX];
        app.update();
        assert!(app.world().get_entity(piece).is_err());
        assert_refused(&mut app, ConstructionRefusal::Piece(PieceError::Changed(1)));
    }

    /// The game's destruction stream must close through the shipped lifecycle and show its cause
    /// in the lobby. Merely logging a typed refusal, or leaving reconnect alive, fails this witness.
    #[test]
    fn a_construction_refusal_closes_the_match_and_reaches_the_players_lobby() {
        use super::super::matchmaking::{MatchClosed, ServerGone};
        use bevy::ecs::message::MessageCursor;
        let _udp = super::super::test_harness::lock_real_udp_test();
        let (mut server, mut client) = super::super::client::match_exit::in_match();
        client.init_resource::<Record>();
        install_client(&mut client);
        let expected = ServerGone::Construction(ConstructionRefusal::DuplicateLedgers).told();
        // Fixture: two active peer ledger entities delivered through the installed receive edge.
        for _ in 0..2 {
            client
                .world_mut()
                .spawn((Ledger::default(), WorldGeneration::default()));
        }
        let mut closed = MessageCursor::<MatchClosed>::default();
        let mut observed = false;
        for _ in 0..8 {
            server.update();
            client.update();
            let causes: Vec<_> = closed
                .read(client.world().resource::<Messages<MatchClosed>>())
                .cloned()
                .collect();
            if !causes.is_empty() {
                assert_eq!(causes, [MatchClosed::Ended(expected.to_string())]);
                observed = true;
                break;
            }
        }
        assert!(observed, "the receive refusal reaches the match-close path");
        assert!(matches!(
            client
                .world()
                .resource::<super::super::client::ClosedConnection>()
                .cause,
            Some(super::super::matchmaking::ServerGone::Construction(
                ConstructionRefusal::DuplicateLedgers
            ))
        ));
        // The wire entities normally belong to the link; this injected fixture owns their cleanup.
        let ledgers: Vec<_> = client
            .world_mut()
            .query_filtered::<Entity, With<Ledger>>()
            .iter(client.world())
            .collect();
        for entity in ledgers {
            client.world_mut().despawn(entity);
        }
        super::super::client::match_exit::advance_past_reconnect_window(&mut client);
        for _ in 0..8 {
            client.update();
        }
        assert_eq!(
            client
                .world_mut()
                .query_filtered::<(), With<NetcodeClient>>()
                .iter(client.world())
                .count(),
            0
        );
        assert_eq!(
            *client.world().resource::<State<crate::flow::Flow>>().get(),
            crate::flow::Flow::Lobby
        );
        assert!(
            client
                .world_mut()
                .query::<&Text>()
                .iter(client.world())
                .any(|text| text.0.contains(&*expected))
        );
    }

    /// Admission must stop duplicate ownership before the same chunk can be drawn twice.
    /// Different birth ticks remain legal while a parent's retirement is in flight.
    #[test]
    fn duplicate_chunk_owners_are_refused_before_presentation() {
        let mut app = replica();
        for born in [3, 5] {
            app.world_mut().spawn((
                Piece {
                    construction: 1,
                    chunks: vec![0],
                    born,
                    retired: None,
                },
                WorldGeneration::default(),
            ));
        }
        app.update();
        assert!(
            app.world()
                .resource::<Messages<super::super::matchmaking::ServerGone>>()
                .is_empty()
        );
        app.world_mut().spawn((
            Piece {
                construction: 1,
                chunks: vec![0],
                born: 5,
                retired: None,
            },
            WorldGeneration::default(),
        ));
        app.update();
        assert_refused(
            &mut app,
            ConstructionRefusal::Piece(PieceError::DuplicateOwnership {
                construction: 1,
                chunk: 0,
                born: 5,
            }),
        );
    }

    /// A replica has no local substitute for the shared interpolation cursor before sync.
    #[test]
    fn an_unsynchronized_replica_has_no_presentation_cursor() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = replica();
        *app.world_mut().resource_mut::<PresentationClock>() = PresentationClock::At {
            tick: 100,
            overstep: 0.5,
        };
        app.world_mut()
            .run_system_once(publish_presentation_clock)
            .unwrap();
        let clock = *app.world().resource::<PresentationClock>();
        for tick in [0, 1, 100, u32::MAX] {
            assert_eq!(clock.since(tick), None);
        }
    }

    fn assert_refused(app: &mut App, expected: ConstructionRefusal) {
        let causes: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<super::super::matchmaking::ServerGone>>()
            .drain()
            .map(|cause| cause.to_string())
            .collect();
        assert_eq!(causes, [expected.to_string()]);
    }

    /// A HOLE CROSSES THE WIRE WHOLE, IN A LATE JOINER'S SNAPSHOT TOO: a ledger holding hole
    /// entries, encoded as replicon encodes it (postcard) and decoded, is the same ledger; so is an
    /// entry sent alone as a diff, with its position. One hole entry costs 27 bytes for the fixture
    /// cut (a chunk index past 127, millimetres past ±63, a tick past eight minutes at 32 Hz) and 43
    /// at most; its position adds 3 from 16384 entries to 2097151. The replicas' holes are these
    /// entries, and [`crate::construction::breakage::HOLES_PER_CHUNK`] bounds the record by them.
    #[test]
    fn a_hole_crosses_the_wire_whole() {
        let typical = Entry {
            construction: 3,
            event: Event::Hole(
                200,
                Hole {
                    from: [-120, 80, 100],
                    way: [328, 164, -32764],
                    long: 200,
                    front: 51,
                    back: 185,
                    speed: 13,
                    burst: false,
                },
            ),
            tick: 20_000,
        };
        let widest = Entry {
            construction: u16::MAX,
            event: Event::Hole(
                u16::MAX,
                Hole {
                    from: [i16::MIN; 3],
                    way: [i16::MAX; 3],
                    long: u16::MAX,
                    front: u16::MAX,
                    back: u16::MAX,
                    speed: u16::MAX,
                    burst: true,
                },
            ),
            tick: u32::MAX,
        };
        let ledger = Ledger::from(vec![typical, widest]);
        let bytes = postcard::to_allocvec(&ledger).unwrap();
        assert_eq!(postcard::from_bytes::<Ledger>(&bytes).unwrap(), ledger);
        let diff = Appended {
            at: 16_384,
            entry: typical,
        };
        let sent = postcard::to_allocvec(&diff).unwrap();
        assert_eq!(postcard::from_bytes::<Appended>(&sent).unwrap(), diff);
        assert_eq!(postcard::to_allocvec(&typical).unwrap().len(), 27);
        assert_eq!(sent.len(), 30);
        assert_eq!(postcard::to_allocvec(&widest).unwrap().len(), 43);
    }
}
