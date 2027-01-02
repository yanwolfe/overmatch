//! The game's damage model: pen cam recordings on the authority (the server and offline play,
//! never a net client), one [`PenetrationReport`] per main-gun round ([`FireMechanism::Single`]) and encounter
//! of its path with a tank alive at the strike, emitted as a [`RecordedShot`]. Automatic fire
//! records nothing. A husk opens no new encounter; the knockout shot keeps its strike pose.
//!
//! An encounter runs from the round's first mark on a tank until its record is finished; a round
//! that strikes the tank again after that, say off another tank's armour, opens the next encounter,
//! whose record reads only the marks and settles from its own first mark on. A record is built the
//! tick its encounter finishes, before any later mark exists, so it ends where the next begins: a
//! shell's encounters with one tank partition its marks and its loss there, no dose in two records.
//! A dose whose mark touches no volume of the tank (another tank's spall reaching it) opens no
//! encounter, and lands in a record only while one is open.
//!
//! A recorded shell is born with its [`ShotRecording`]. After each march step the shell notes every
//! tank its new marks touch ([`MarchRecorder::note`]): an encounter opened has the tank's
//! components' pools read there. A mark a crossing's playback logs carries its immutable
//! contact-time hull frame; [`pose_struck`] gives every other mark (a burst or a witness box met
//! in open air) the frame its tick ends on, and reads servo angles before damage consequences can
//! detach a turret. A shell that despawns hands its
//! logs to the [`ShotRecorder`] ([`keep_spent`]), so a record never depends on how long the shell
//! lives.
//!
//! The record's pool figures are the shot's own ([`crate::ballistics::ShotDose`], see
//! [`super::record`]). A record does not say that its shot knocked the tank out: the knockout names
//! its record ([`crate::damage::KnockoutHit`]). For that each emptied pool goes into the tick's log
//! with the shot and its open encounter ([`MarchRecorder::log_emptied`]), automatic fire
//! included, which can empty pools though it is not recorded.
//!
//! An encounter's record is finished ([`finish_records`]) once the shell ended, or is clear of the
//! tank's colliders with no fuze that tank armed still running: a burst wherever the delay ends is
//! the encounter's. A tank despawned by then gets no record; one whose combatant has a new tank gets
//! it under the life that was struck ([`Struck::life`]).
//! Every new encounter is posed before damage consequences can detach a turret; an encounter
//! already open keeps that pose after the knockout.

use std::collections::BTreeMap;

use avian3d::prelude::{Position, Rotation};
use bevy::ecs::system::{SystemParam, SystemState};
use bevy::prelude::*;

use super::record::{self, HullFrame, ShotFacts, ShotLog, StruckTank};
use super::wire::TankLife;
use super::{PenetrationReport, Stance};
use crate::ballistics::{
    ArmourMark, BurstField, ComponentHealth, ExternalArmour, FireShell, PenetrationMarks,
    Projectile as Flying, ShellPath, ShotDose, SpallCone, SpallMarks, VolumeCrossing,
};
use crate::damage::{
    DamageConsequences, EmptiedPools, Emptier, KnockoutReason, TankKnockedOut, TankVolumes,
    VolumeOf,
};
use crate::kind::Kind;
use crate::spec::FireMechanism;
use crate::state::{GameplaySet, SimPhase};
use crate::tank::{Rig, Weapon, rig_world_pose};
use crate::{ClientReplica, CombatantId, CombatantLife, ShotClock, ShotId};

/// How far (m) a shell must be outside a struck tank's armour set's live box before its record is
/// finished: DERIVED to cover the tank's travel in a tick (~0.34 m at 11 m/s and 32 Hz)
/// and the round's own radius, so a shell that ended a tick between two of the tank's plates is
/// still inside.
const CLEAR_MARGIN: f32 = 0.5;

/// A finished record: the tank the round struck and the life of its combatant it is (`None` for a
/// tank no match spawned), its shot identity when keyed, which of the round's encounters with the tank it is (0 the
/// first), the [`ShotClock`] ticks the encounter opened and finished on (0 where no clock runs), the
/// authority outcome a replica draws as the encounter's impact ([`sanctioned_outcome`]), the struck
/// hull's pose (WORLD) when the encounter opened, and the report.
#[derive(Message)]
pub(crate) struct RecordedShot {
    pub life: Option<TankLife>,
    pub shot: Option<ShotId>,
    pub encounter: u32,
    pub contact_tick: u32,
    pub completion_tick: u32,
    pub outcome: Option<u32>,
    pub hull: Option<(Vec3, Quat)>,
    pub report: PenetrationReport,
}

/// The authority's recording state.
#[derive(Resource, Default)]
pub(crate) struct ShotRecorder {
    /// Recordings whose shell despawned with an encounter unfinished, with its logs.
    spent: Vec<Spent>,
    /// Encounters not yet finished, live or spent.
    open: usize,
    /// An encounter has a frame this tick's [`pose_struck`] has not filled.
    unposed: bool,
    /// The game's damage model: first contacts with husks since the authority started, at most
    /// one per round and tank, including automatic fire. Later marks cannot reclassify a strike
    /// that began while the tank was alive.
    husk_strikes: u64,
}

impl ShotRecorder {
    /// The husk strikes counted since the authority started; the server's stats line reports its
    /// rise per period.
    pub(crate) fn husk_strikes(&self) -> u64 {
        self.husk_strikes
    }
}

#[cfg(test)]
impl ShotRecorder {
    /// Nothing held or open.
    pub(crate) fn is_idle(&self) -> bool {
        self.spent.is_empty() && self.open == 0 && !self.unposed
    }
}

/// A recording whose shell despawned, and the shell's logs.
struct Spent {
    recording: ShotRecording,
    marks: Vec<ArmourMark>,
    cones: Vec<SpallCone>,
    burst: Option<BurstField>,
    path: Vec<Vec3>,
    dose: ShotDose,
}

/// A recorded round: the facts the march does not carry and every encounter of its path with a tank.
///
/// Invariant: born with the shell, on the authority only. See ADR-0014.
#[derive(Component, Default)]
pub(crate) struct ShotRecording {
    facts: ShotFacts,
    shot: Option<ShotId>,
    struck: Vec<Struck>,
}

/// One encounter of a recorded round's path with a tank.
struct Struck {
    tank: Entity,
    /// Whose tank it was when struck: its combatant leaves it at the parting, which may come while
    /// the encounter is open. `None` for a tank no match spawned.
    life: Option<TankLife>,
    /// Which of the round's encounters with the tank, 0 the first.
    encounter: u32,
    /// The [`ShotClock`] tick it opened on.
    contact_tick: u32,
    /// The encounter's first mark.
    from: usize,
    /// Its components and the pool units each held when the encounter opened.
    boxes: Vec<(Entity, u32)>,
    /// `(first mark, hull frame)` in mark order. A mark logged outside a crossing's playback is
    /// `None` until [`pose_struck`], in the same tick; one march step can log it before or after a
    /// framed one.
    frames: Vec<(usize, Option<HullFrame>)>,
    /// `None` until [`pose_struck`] reads it off the live tank.
    stance: Option<Stance>,
    done: bool,
}

impl ShotRecording {
    /// The round's open encounter with `tank`: the one whose record will show what the round does
    /// to it now. A dose from a burst in the open, after the round has left the tank, is in none.
    fn open_with(&self, tank: Entity) -> Option<u32> {
        let mut struck = self.struck.iter();
        Some(struck.find(|s| s.tank == tank && !s.done)?.encounter)
    }

    /// The recording for `fire`, fired from `weapon` when a tank's weapon fired it.
    pub(crate) fn of(fire: &FireShell, weapon: Option<&Weapon>) -> Self {
        Self {
            facts: ShotFacts {
                shooter: None,
                launch: fire.birth,
                muzzle: fire.shooter.map(|_| fire.origin),
                projectile: weapon.map_or_else(String::new, |weapon| weapon.name.clone()),
                caliber_mm: fire.caliber * 1000.0,
                mass_kg: fire.mass,
                round: weapon
                    .zip(fire.shooter)
                    .and_then(|(weapon, source)| weapon.rounds.get(usize::from(source.round)))
                    .map_or_else(String::new, |round| round.key.clone()),
            },
            shot: fire.shot,
            struck: Vec::new(),
        }
    }

    /// Whether `fire` is a round the recorder records: a main-gun round.
    pub(crate) fn records(fire: &FireShell) -> bool {
        fire.mechanism == FireMechanism::Single
    }
}

/// The march's access to the recorder.
#[derive(SystemParam)]
pub(crate) struct MarchRecorder<'w, 's> {
    recorder: Option<ResMut<'w, ShotRecorder>>,
    /// `None` where no consequence chain is mounted to read it.
    emptied: Option<ResMut<'w, EmptiedPools>>,
    clock: Option<Res<'w, ShotClock>>,
    tanks: Query<'w, 's, &'static TankVolumes>,
    lives: Query<'w, 's, (&'static CombatantId, &'static CombatantLife)>,
    knocked_out: Query<'w, 's, (), With<TankKnockedOut>>,
    main_armour: MainArmour<'w, 's>,
}

/// The volumes of the main armour, as a record classes them (`record::class_of`).
pub(crate) type MainArmour<'w, 's> =
    Query<'w, 's, &'static VolumeOf, (Without<ComponentHealth>, Without<ExternalArmour>)>;

/// The game's damage model: whether the last of `log` is the round's burst inside `tank`: behind main
/// armour the round went through. The mark's own `inside` is the tank's box, which also holds a burst
/// on its outer face or beside its turret.
fn burst_inside(log: &[ArmourMark], tank: Entity, main_armour: &MainArmour) -> bool {
    let Some((ArmourMark::Burst { inside, .. }, before)) = log.split_last() else {
        return false;
    };
    *inside == Some(tank)
        && through_main_armour(crate::ballistics::crossed(before), tank, main_armour)
}

/// The game's damage model: whether a round that crossed `volumes` went through main armour of `tank`.
pub(crate) fn through_main_armour<'v>(
    mut volumes: impl Iterator<Item = &'v VolumeCrossing>,
    tank: Entity,
    main_armour: &MainArmour,
) -> bool {
    volumes.any(|crossed| {
        crossed.perforated
            && (main_armour.get(crossed.volume)).is_ok_and(|owner| owner.tank() == tank)
    })
}

impl MarchRecorder<'_, '_> {
    /// After a shell's march step: note each tank its marks touch from the `(marks, reached)`
    /// cursors on in its `recording`, in the tank's open encounter or a new one. A crossing touches
    /// a tank when it reaches it ([`PenetrationMarks::reached`]); every other mark when it is
    /// logged.
    pub(crate) fn note(
        &mut self,
        contacted: &mut Vec<Entity>,
        recording: Option<&mut Mut<ShotRecording>>,
        marks: &PenetrationMarks,
        (marks_from, reached_from): (usize, usize),
        owners: &Query<&VolumeOf>,
        health: &Query<&mut ComponentHealth>,
    ) {
        let Some(recorder) = self.recorder.as_mut() else {
            return;
        };
        let owner = |volume: Entity| owners.get(volume).ok().map(VolumeOf::tank);
        let touched = |mark: &ArmourMark| -> Vec<Entity> {
            let mut touched: Vec<Entity> = match mark {
                ArmourMark::Bounce { struck, .. } => owner(*struck).into_iter().collect(),
                // A crossing touches each tank when it reaches it (`PenetrationMarks::reached`).
                ArmourMark::Crossing { .. } => Vec::new(),
                ArmourMark::Wound { volumes, .. } => volumes
                    .iter()
                    .filter_map(|crossed| owner(crossed.volume))
                    .collect(),
                ArmourMark::Burst { tank, .. } => tank.iter().copied().collect(),
            };
            touched.sort();
            touched.dedup();
            touched
        };
        let mut events: Vec<(usize, Entity)> = marks.reached[reached_from..].to_vec();
        for (index, mark) in marks.log.iter().enumerate().skip(marks_from) {
            events.extend(touched(mark).into_iter().map(|tank| (index, tank)));
        }
        events.sort_by_key(|&(index, _)| index);
        for &(_, tank) in &events {
            if !contacted.contains(&tank) {
                contacted.push(tank);
                recorder.husk_strikes += u64::from(self.knocked_out.contains(tank));
            }
        }
        let Some(recording) = recording else {
            return;
        };
        let tick = self.clock.as_ref().map_or(0, |clock| clock.0.raw());
        for (index, tank) in events {
            let latest = recording
                .struck
                .iter()
                .rposition(|struck| struck.tank == tank);
            let at = match latest {
                Some(at) if !recording.struck[at].done => at,
                _ => {
                    // The game's damage model: a husk has no new encounter. This read is
                    // before this tick's knockout consequences, so the knockout shot records.
                    if self.knocked_out.contains(tank) {
                        continue;
                    }
                    let encounter = latest.map_or(0, |at| recording.struck[at].encounter + 1);
                    let boxes = self
                        .tanks
                        .get(tank)
                        .into_iter()
                        .flat_map(|volumes| volumes.iter())
                        .filter_map(|volume| Some((volume, health.get(volume).ok()?.held())))
                        .collect();
                    let life = (self.lives.get(tank).ok())
                        .map(|(&combatant, &life)| TankLife { combatant, life });
                    recording.struck.push(Struck {
                        tank,
                        life,
                        encounter,
                        contact_tick: tick,
                        from: index,
                        boxes,
                        frames: Vec::new(),
                        stance: None,
                        done: false,
                    });
                    recorder.open += 1;
                    recording.struck.len() - 1
                }
            };
            let struck = &mut recording.struck[at];
            if let Some(frame) = marks.frames.get(&(index, tank)) {
                struck.frames.push((index, Some(*frame)));
                recorder.unposed |= struck.stance.is_none();
            } else if !matches!(struck.frames.last(), Some((_, None))) {
                struck.frames.push((index, None));
                recorder.unposed = true;
            }
        }
    }

    /// Log the pools `dose` emptied from `emptied_from` on ([`EmptiedPools`]), after [`Self::note`]
    /// has opened the encounters of the same march step.
    pub(crate) fn log_emptied(
        &mut self,
        shot: Option<ShotId>,
        recording: Option<&ShotRecording>,
        (marks, dose): (&PenetrationMarks, &ShotDose),
        emptied_from: usize,
        owners: &Query<&VolumeOf>,
    ) {
        let Some(log) = self.emptied.as_mut() else {
            return;
        };
        for &volume in &dose.emptied()[emptied_from..] {
            let owner = owners.get(volume).ok();
            let by = (dose.settles(volume).iter().find(|settle| settle.emptied()))
                .expect("a pool is emptied by a settle of its box");
            let burst_inside = owner.is_some_and(|owner| {
                burst_inside(&marks.log[..=by.mark], owner.tank(), &self.main_armour)
            });
            let encounter = recording
                .zip(owner)
                .and_then(|(recording, owner)| recording.open_with(owner.tank()));
            log.push(
                volume,
                Emptier {
                    reason: if burst_inside {
                        KnockoutReason::BurstInside
                    } else {
                        KnockoutReason::CrewLoss
                    },
                    shot,
                    encounter,
                },
            );
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<ShotRecorder>()
        .add_message::<RecordedShot>()
        .add_observer(keep_spent)
        .add_systems(
            FixedPostUpdate,
            (
                pose_struck
                    .after(SimPhase::ProjectileMarch)
                    .before(DamageConsequences)
                    .run_if(|recorder: Res<ShotRecorder>| recorder.unposed),
                finish_records
                    .in_set(SimPhase::RecordedConsequences)
                    .run_if(|recorder: Res<ShotRecorder>| recorder.open > 0),
            )
                .in_set(GameplaySet)
                .run_if(not(resource_exists::<ClientReplica>)),
        );
}

/// Hand a despawning recorded shell's recording and logs to the recorder while it has an encounter
/// to finish.
fn keep_spent(
    remove: On<Remove<ShotRecording>>,
    mut shells: Query<(
        &mut ShotRecording,
        &mut PenetrationMarks,
        &mut SpallMarks,
        &mut ShellPath,
        &mut ShotDose,
    )>,
    recorder: Option<ResMut<ShotRecorder>>,
) {
    let (Some(mut recorder), Ok((mut recording, mut marks, mut spall, mut path, mut dose))) =
        (recorder, shells.get_mut(remove.entity))
    else {
        return;
    };
    if recording.struck.iter().all(|struck| struck.done) {
        return;
    }
    recorder.spent.push(Spent {
        recording: std::mem::take(&mut *recording),
        marks: std::mem::take(&mut marks.log),
        cones: std::mem::take(&mut spall.cones),
        burst: spall.burst.take(),
        path: std::mem::take(&mut path.points),
        dose: std::mem::take(&mut *dose),
    });
}

/// The game's damage model: fill every frame this tick's marks left open and read each struck
/// tank's stance the first time.
fn pose_struck(world: &mut World) {
    world.resource_mut::<ShotRecorder>().unposed = false;
    let mut live = world.query::<&ShotRecording>();
    let mut tanks = BTreeMap::<Entity, bool>::new();
    for struck in live
        .iter(world)
        .chain(
            world
                .resource::<ShotRecorder>()
                .spent
                .iter()
                .map(|spent| &spent.recording),
        )
        .flat_map(|recording| &recording.struck)
    {
        if struck.stance.is_none() || struck.frames.iter().any(|(_, frame)| frame.is_none()) {
            *tanks.entry(struck.tank).or_default() |= struck.stance.is_none();
        }
    }
    let posed: Vec<(Entity, Option<HullFrame>, Option<Stance>)> = tanks
        .into_iter()
        .map(|(tank, needs_stance)| {
            let frame = hull_frame(world, tank);
            // The game's damage model captures the stance once at the living strike. A later frame
            // placement must not read a mechanism that may have detached after that strike.
            let stance = if needs_stance {
                record::stance(world, tank)
            } else {
                None
            };
            (tank, frame, stance)
        })
        .collect();
    let pose = |struck: &mut Struck| {
        let Some((_, frame, stance)) = posed.iter().find(|(tank, ..)| *tank == struck.tank) else {
            return;
        };
        for (_, slot) in &mut struck.frames {
            *slot = slot.or(*frame);
        }
        if let Some(stance) = stance {
            struck.stance.get_or_insert_with(|| stance.clone());
        } // A captured stance stays in place; a despawned tank supplies no new one.
    };
    let mut live = world.query::<&mut ShotRecording>();
    for mut recording in live.iter_mut(world) {
        recording.struck.iter_mut().for_each(pose);
    }
    for spent in &mut world.resource_mut::<ShotRecorder>().spent {
        spent.recording.struck.iter_mut().for_each(pose);
    }
}

/// The game's damage model: the hull frame of `tank` at the end of the march's tick, from its
/// body's pose, before consequences can detach its parts.
fn hull_frame(world: &mut World, tank: Entity) -> Option<HullFrame> {
    let hull = world.get::<Rig>(tank)?.hull;
    let (position, rotation) = (
        world.get::<Position>(tank)?.0,
        world.get::<Rotation>(tank)?.0,
    );
    let mut state = SystemState::<(Query<&ChildOf>, Query<&Transform>)>::new(world);
    let (parents, locals) = state.get(world).ok()?;
    let (at, turn) = rig_world_pose(hull, tank, position, rotation, &parents, &locals)?;
    Some(HullFrame::posed(at, turn))
}

/// Finish every encounter whose shell ended, or is clear of the tank with no fuze that tank armed
/// still running, and emit its record.
fn finish_records(world: &mut World) {
    let spent = std::mem::take(&mut world.resource_mut::<ShotRecorder>().spent);
    let mut finished: Vec<(Entity, usize)> = Vec::new();
    let mut records = Vec::new();
    let mut live = world.query::<(Entity, &ShotRecording, Option<&Flying>, &Transform)>();
    for (shell, recording, flying, at) in live.iter(world) {
        for (index, struck) in recording.struck.iter().enumerate() {
            let open = flying.is_some_and(|round| {
                round.armed_by(struck.tank) || !clear_of(world, struck.tank, at.translation)
            });
            if struck.done || open {
                continue;
            }
            finished.push((shell, index));
            if let Some(log) = ShotLog::read(world, shell) {
                records.extend(recorded(world, recording, struck, &log));
            }
        }
    }
    let mut closed = finished.len();
    for spent in &spent {
        let log = ShotLog {
            marks: &spent.marks,
            cones: &spent.cones,
            burst: spent.burst.as_ref(),
            path: &spent.path,
            dose: Some(&spent.dose),
        };
        for struck in spent.recording.struck.iter().filter(|struck| !struck.done) {
            closed += 1;
            records.extend(recorded(world, &spent.recording, struck, &log));
        }
    }
    for (shell, index) in finished {
        if let Some(mut recording) = world.get_mut::<ShotRecording>(shell) {
            recording.struck[index].done = true;
        }
    }
    {
        let mut recorder = world.resource_mut::<ShotRecorder>();
        recorder.open = recorder.open.saturating_sub(closed);
    }
    world.write_message_batch(records);
}

/// The record of `recording`'s round in encounter `struck`, its logs `log`; `None` where the tank
/// is gone or the encounter opens no pen cam.
fn recorded(
    world: &World,
    recording: &ShotRecording,
    struck: &Struck,
    log: &ShotLog,
) -> Option<RecordedShot> {
    world.get_entity(struck.tank).ok()?;
    let frames: Vec<_> = (struck.frames.iter())
        .map(|&(mark, frame)| Some((mark, frame?)))
        .collect::<Option<_>>()
        .expect("the game's damage model poses every mark on a live tank in the tick that logs it");
    let hull = frames.first().map(|(_, frame)| frame.pose());
    let stance = struck
        .stance
        .as_ref()
        .expect("the game's damage model poses every live struck tank before finishing its record")
        .clone();
    let tank = StruckTank::recorded(
        struck.tank,
        struck.from,
        frames,
        stance,
        struck.boxes.clone(),
    );
    let mut report = record::report_from(world, &tank, log, &recording.facts)?;
    let kind = (world.get::<Kind>(struck.tank)).expect("a tank comes with its Kind, in one batch");
    report.vehicle = Some(kind.id().to_string());
    Some(RecordedShot {
        life: struck.life,
        shot: recording.shot,
        encounter: struck.encounter,
        contact_tick: struck.contact_tick,
        completion_tick: world
            .get_resource::<ShotClock>()
            .map_or(0, |clock| clock.0.raw()),
        outcome: sanctioned_outcome(log.marks, struck.from),
        hull,
        report,
    })
}

/// The game's damage model: the explanation's first-receipt ordinal for the encounter whose
/// first mark is `marks[from]`. Bounces take their sequence and the initial crossing takes the
/// count of preceding bounces (`ShellTerminal::after_bounces`). Later crossings render from
/// public paths, but this explanation receipt mapper returns `None` for those encounters.
///
/// [`ShellRicochet::sequence`]: crate::ballistics::ShellRicochet
/// [`ShellTerminal::after_bounces`]: crate::ballistics::ShellTerminal
fn sanctioned_outcome(marks: &[ArmourMark], from: usize) -> Option<u32> {
    let before = marks.get(..from)?;
    if before
        .iter()
        .any(|mark| matches!(mark, ArmourMark::Crossing { .. }))
    {
        return None;
    }
    // Neither a witness mark nor a burst is an outcome the authority numbers: the ordinal counts
    // bounces, and the outcome drawn is the encounter's first contact with a face, which for a shell
    // that burst on it is its nose piece's.
    let ordinal = before
        .iter()
        .filter(|mark| matches!(mark, ArmourMark::Bounce { .. }))
        .count();
    marks.get(from..)?.iter().find(|mark| {
        matches!(
            mark,
            ArmourMark::Bounce { .. } | ArmourMark::Crossing { .. }
        )
    })?;
    u32::try_from(ordinal).ok()
}

/// Whether `shell` still flies inside `tank`'s bounds or holds a fuze armed by it: the state that holds an encounter open
/// ([`finish_records`]).
#[cfg(test)]
pub(crate) fn round_inside(world: &World, tank: Entity, shell: Entity) -> bool {
    let at = world.get::<Transform>(shell).map(|at| at.translation);
    world.get::<Flying>(shell).is_some_and(|round| {
        round.armed_by(tank) || at.is_some_and(|at| !clear_of(world, tank, at))
    })
}

/// Whether `point` (WORLD) is clear of `tank`'s armour set, posed live, by [`CLEAR_MARGIN`]; a tank
/// with no set, or none of whose parts remain, is clear of everything.
fn clear_of(world: &World, tank: Entity, point: Vec3) -> bool {
    crate::ballistics::armour_set::live_box(world, tank).is_none_or(|(min, max)| {
        point.cmplt(min - CLEAR_MARGIN).any() || point.cmpgt(max + CLEAR_MARGIN).any()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's damage model: a knockout names the record that shows its deciding dose, and the
    /// kill cam plays what it names. A mutant that names the round's latest encounter, finished or
    /// not, sends the player to an earlier hit.
    #[test]
    fn a_finished_encounter_names_no_later_dose() {
        let mut world = World::new();
        let [tank, other] = [(); 2].map(|()| world.spawn_empty().id());
        let struck = |tank, encounter, done| Struck {
            tank,
            life: None,
            encounter,
            contact_tick: 0,
            from: 0,
            boxes: Vec::new(),
            frames: Vec::new(),
            stance: None,
            done,
        };
        let mut recording = ShotRecording {
            facts: ShotFacts::default(),
            shot: None,
            struck: vec![struck(tank, 0, true), struck(other, 0, false)],
        };
        assert_eq!(recording.open_with(tank), None);
        assert_eq!(recording.open_with(other), Some(0));
        recording.struck.push(struck(tank, 1, false));
        assert_eq!(recording.open_with(tank), Some(1));
    }

    /// The game's damage model: the server reports rounds, not march ticks. A first contact
    /// while alive is never reclassified by later witness/reach marks after knockout.
    #[test]
    fn husk_statistics_count_first_contact_once_per_round_and_tank() {
        for husk_at_contact in [true, false] {
            let mut world = World::new();
            world.init_resource::<ShotRecorder>();
            let tank = world.spawn_empty().id();
            if husk_at_contact {
                world.entity_mut(tank).insert(TankKnockedOut::crew_loss());
            }
            let mut marks = PenetrationMarks::default();
            let mut contacted = Vec::new();
            let mut state =
                SystemState::<(MarchRecorder, Query<&VolumeOf>, Query<&mut ComponentHealth>)>::new(
                    &mut world,
                );
            for step in 0..3 {
                marks.reached.push((step, tank));
                let (mut recorder, owners, health) = state.get_mut(&mut world).unwrap();
                recorder.note(&mut contacted, None, &marks, (0, step), &owners, &health);
                world.entity_mut(tank).insert(TankKnockedOut::crew_loss());
            }
            assert_eq!(
                world.resource::<ShotRecorder>().husk_strikes(),
                u64::from(husk_at_contact),
                "one round's later marks neither recount a husk nor turn its living strike into one"
            );
        }
    }

    /// The game's damage model: an encounter opened while the target lived keeps its strike
    /// angles when later static-frame placement runs after knockout. The record still needs a
    /// hull frame, but the detached mechanism cannot supply new angles. Fixture pose data.
    #[test]
    fn an_open_encounter_keeps_its_pose_after_knockout() {
        let mut world = World::new();
        world.init_resource::<ShotRecorder>();
        let tank = world
            .spawn((
                Transform::default(),
                GlobalTransform::default(),
                Position(Vec3::ZERO),
                Rotation::IDENTITY,
                crate::tank::TankServos::for_count(1),
                TankKnockedOut::by(KnockoutReason::COOKOFF),
            ))
            .id();
        world.entity_mut(tank).insert(Rig {
            hull: tank,
            turret: tank,
            gunner_yaw: tank,
            gun: tank,
            muzzle: tank,
        });
        let stance = Stance {
            servo_deg: BTreeMap::from([("fixture servo".to_owned(), 42.0)]),
            ..default()
        };
        let shell = world
            .spawn(ShotRecording {
                facts: ShotFacts::default(),
                shot: None,
                struck: vec![Struck {
                    tank,
                    life: None,
                    encounter: 0,
                    contact_tick: 0,
                    from: 0,
                    boxes: Vec::new(),
                    frames: vec![
                        (0, Some(HullFrame::posed(Vec3::ZERO, Quat::IDENTITY))),
                        (1, None),
                    ],
                    stance: Some(stance.clone()),
                    done: false,
                }],
            })
            .id();
        assert!(
            StruckTank::capture(&mut world, tank).is_none(),
            "a husk opens no new capture"
        );
        pose_struck(&mut world);
        let struck = &world.get::<ShotRecording>(shell).unwrap().struck[0];
        assert_eq!(struck.stance.as_ref(), Some(&stance));
        assert!(
            struck.frames[1].1.is_some(),
            "the later hull frame is filled"
        );
    }
}
