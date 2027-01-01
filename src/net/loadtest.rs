//! The video game's destruction workload, game state only. `scripts/perf/collapse.sh --schedule`
//! owns `OVERMATCH_LOADTEST`: JSON naming map instances and times after combat admission, read on
//! the recorder's tick clock: an event fires on the first recorder tick at or after its time
//! ([`TickSpan::from_secs`]), so two runs fell a target on the same tick, and a server under its
//! rate fells it later in wall time. The wall clock's phase
//! against the tick grid is set by the catch-up after the start, and moved an event's tick
//! between two runs (MEASURED, `.agents/scratch/capacity-lane-report.md`).
//! Support-removal work is derived from each construction's own volume pools. The ordinary
//! deposit, law, launch and replication paths perform the break; this is an instrument, not fire.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

use avian3d::prelude::{
    Collider, ColliderTransform, LinearVelocity, Position, RigidBodyColliders, Rotation, Sleeping,
};
use bevy::{platform::collections::HashMap, prelude::*};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    battle::BattleState,
    contact_census::ContactTick,
    harness::{LeverError, env_text},
};
use crate::{
    CombatantId,
    ballistics::{BallisticVolume, DeliveredLine},
    command::TankCommand,
    construction::{
        Body, Element,
        breakage::{
            Breakage, Event, Piece, Record,
            felling::{fell, felling_lines, supports},
        },
    },
    cost::{TankCensus, TickSample, Trace, stages::NamedCounts},
    scatter::MapInstance,
    sim_tick::TickSpan,
    state::GameplaySet,
    tank::Tank,
};

pub(super) const LEVER: &str = "OVERMATCH_LOADTEST";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Recipe {
    tanks: usize,
    events: Vec<Break>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Break {
    at_s: f64,
    instances: Vec<String>,
}

impl Recipe {
    /// The recipe and each event's recorder tick, rounded up to the first at or after its time.
    fn parse(text: &str) -> Result<(Self, Vec<TickSpan>), LeverError> {
        let invalid = || {
            LeverError::invalid(
                LEVER,
                text,
                "JSON {tanks: positive count, events: [{at_s: finite nonnegative seconds in ascending order, instances: unique map IDs}]}; every instance occurs once",
            )
        };
        let recipe: Self = serde_json::from_str(text).map_err(|_| invalid())?;
        let mut ids = BTreeSet::new();
        if recipe.tanks == 0
            || recipe.events.is_empty()
            || recipe.events.iter().any(|event| {
                !event.at_s.is_finite()
                    || event.at_s < 0.0
                    || event.instances.is_empty()
                    || event
                        .instances
                        .iter()
                        .any(|id| id.is_empty() || !ids.insert(id))
            })
            || recipe
                .events
                .windows(2)
                .any(|pair| pair[0].at_s > pair[1].at_s)
        {
            return Err(invalid());
        }
        let ticks = (recipe.events.iter())
            .map(|event| {
                TickSpan::from_secs(event.at_s).map_err(|error| {
                    LeverError::invalid(
                        LEVER,
                        text,
                        format!("every at_s on the recorder's tick clock, but {error}"),
                    )
                })
            })
            .collect::<Result<_, _>>()?;
        Ok((recipe, ticks))
    }
}

#[derive(Resource)]
pub(super) struct Loadtest {
    recipe: Recipe,
    /// Each event's recorder tick, in recipe order.
    event_ticks: Vec<TickSpan>,
    state: RunState,
    pub(super) trace: Trace<MatchTick>,
    stillness: Stillness,
}

/// The fields a match tick adds to the shared tick schema.
#[derive(Serialize)]
pub(super) struct MatchTick {
    elapsed_s: f64,
    events_fired: usize,
    work: NamedCounts,
    contacts: ContactTick,
    tanks_at: Vec<TankRow>,
}

/// One tank on a match tick, from which the drive readers tell a held tank from a working one and
/// from one its shuttle lost (`scripts/aws/drive_price.py`): its combatant; its place, m; its
/// velocity along its forward axis, m/s, positive forward; `still_ticks`, the recorded ticks since
/// its pose last moved visibly ([`super::contact_census::moved_visibly`] at its bounding radius),
/// zero on the tick it moved; its drive's demand, `[throttle, steer]`; `lost`, whether the
/// server's shuttle has lost it ([`super::harness::ServerDrive::lost`]), false under any other
/// drive; and `touches`, the map IDs of the standing constructions its hull or belts touched in the
/// tick's step.
#[derive(Serialize)]
pub(super) struct TankRow {
    combatant: u64,
    at_m: [f32; 3],
    forward_m_s: f32,
    still_ticks: u32,
    drive: [f32; 2],
    lost: bool,
    touches: Vec<String>,
}

/// What a match tick reads of each tank, of its colliders for its bounding radius, and of the
/// server's drive; no server-driven script, no shuttle to lose a tank.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Tanks<'w, 's> {
    tanks: Query<
        'w,
        's,
        (
            Entity,
            &'static CombatantId,
            &'static Position,
            &'static Rotation,
            &'static LinearVelocity,
            &'static TankCommand,
            &'static RigidBodyColliders,
        ),
        With<Tank>,
    >,
    colliders: Query<'w, 's, (&'static Collider, &'static ColliderTransform)>,
    constructions: Query<'w, 's, &'static MapInstance, With<Body>>,
    drive: Option<Res<'w, super::harness::ServerDrive>>,
}

/// Each combatant's tank: its bounding radius, m, the pose it last moved visibly from, and the
/// recorded ticks since.
#[derive(Default)]
pub(super) struct Stillness(HashMap<u64, (f32, (Vec3, Quat), u32)>);

/// Every combatant's tank, in combatant order, so no query order reaches the trace. Serial: a few reads per
/// tank, its stillness entry and a scan of the tick's tank-construction pairs, over the recipe's
/// tanks, in the collector, outside the tick.
pub(super) fn tank_rows(
    tanks: &Tanks,
    contacts: &ContactTick,
    stillness: &mut Stillness,
) -> Vec<TankRow> {
    let mut rows: Vec<_> = (tanks.tanks.iter())
        .map(
            |(tank, combatant, position, rotation, velocity, drive, members)| {
                let pose = (position.0, rotation.0);
                let still_ticks = match stillness.0.get_mut(&combatant.0) {
                    Some((radius, anchor, ticks)) => {
                        if super::contact_census::moved_visibly(*anchor, pose, *radius) {
                            (*anchor, *ticks) = (pose, 0);
                        } else {
                            *ticks += 1;
                        }
                        *ticks
                    }
                    None => {
                        let radius =
                            super::contact_census::bounding_radius(members, &tanks.colliders);
                        stillness.0.insert(combatant.0, (radius, pose, 0));
                        0
                    }
                };
                TankRow {
                    combatant: combatant.0,
                    at_m: position.0.to_array(),
                    forward_m_s: velocity.0.dot(rotation.0 * Vec3::NEG_Z),
                    still_ticks,
                    drive: [drive.throttle, drive.steer],
                    lost: (tanks.drive.as_ref()).is_some_and(|server| server.lost(tank)),
                    touches: (contacts.tank_standing.iter())
                        .filter(|(touching, _)| *touching == tank)
                        .map(|&(_, construction)| {
                            let placed = tanks.constructions.get(construction);
                            placed
                                .expect("every construction is a placement of the map")
                                .id
                                .clone()
                        })
                        .collect(),
                }
            },
        )
        .collect();
    rows.sort_unstable_by_key(|row| row.combatant);
    rows
}

enum RunState {
    AwaitingAdmission,
    AwaitingCombat {
        targets: Vec<Vec<Target>>,
    },
    Running {
        started: Instant,
        /// Checked targets retain recipe event order; IDs are resolved only at admission.
        targets: Vec<Vec<Target>>,
        next: usize,
        /// Recorder ticks since the start; the start's own tick is zero.
        tick: u32,
    },
}

struct Target {
    root: Entity,
    // No prior record entry means the static root and its initial element volumes still exist.
    lines: Vec<DeliveredLine>,
}

impl Loadtest {
    pub(super) fn tank_count(&self) -> usize {
        self.recipe.tanks
    }

    /// Admission has started the workload clock, so this tick reaches a row.
    pub(super) fn recording(&self) -> bool {
        matches!(self.state, RunState::Running { .. })
    }

    /// Records a tick once admission has started the workload clock, returning its row's
    /// `collector_us`; earlier ticks belong to no workload window. `tanks` reads the tanks' rows
    /// ([`tank_rows`]) for a recorded tick only.
    pub(super) fn record(
        &mut self,
        sample: TickSample,
        work: NamedCounts,
        contacts: ContactTick,
        tanks: impl FnOnce(&ContactTick, &mut Stillness) -> Vec<TankRow>,
    ) -> Option<&mut f64> {
        let RunState::Running { started, next, .. } = &self.state else {
            return None;
        };
        let tanks_at = tanks(&contacts, &mut self.stillness);
        assert_eq!(
            tanks_at.len(),
            sample.tanks,
            "a combatant's tank is a rigid body with its colliders and its command from its spawn"
        );
        let extra = MatchTick {
            elapsed_s: started.elapsed().as_secs_f64(),
            events_fired: *next,
            work,
            contacts,
            tanks_at,
        };
        Some(&mut self.trace.push(sample, extra).collector_us)
    }

    pub(super) fn json(
        &mut self,
        record: &Record,
        constructions: &Query<(&MapInstance, &Breakage), With<Body>>,
        pieces: &LoosePieces,
        now: Instant,
        period: std::time::Duration,
    ) -> Value {
        let mut dust_by_construction = BTreeMap::<u16, usize>::new();
        for entry in &record.entries {
            if matches!(entry.event, Event::Dust(..) | Event::Crushed(..)) {
                *dust_by_construction.entry(entry.construction).or_default() += 1;
            }
        }
        let rest = rest_counts(pieces);
        let targets: Vec<_> = constructions
            .iter()
            .filter(|(id, _)| self.recipe.events.iter().any(|e| e.instances.contains(&id.id)))
            .map(|(id, body)| {
                let falls = body.live.state.fate.iter().filter(|&&fate| fate == crate::construction::fracture::Fate::Fallen).count();
                // A construction with no dust events has a zero census.
                let dust = dust_by_construction.get(&id.ordinal).copied().unwrap_or(0);
                // A target with no loose bodies has zero awake and sleeping groups.
                let Rest { awake, sleeping } = rest.get(&id.ordinal).copied().unwrap_or_default();
                json!({"id": id.id, "falls": falls, "dust": dust, "chunks": body.kind.layout.chunks.len(), "awake": awake, "sleeping": sleeping})
            })
            .collect();
        let (elapsed, next) = match &self.state {
            RunState::AwaitingAdmission | RunState::AwaitingCombat { .. } => (None, 0),
            RunState::Running { started, next, .. } => {
                (Some(now.duration_since(*started).as_secs_f64()), *next)
            }
        };
        let (ticks, sends) = self.trace.drain();
        json!({"recipe": self.recipe, "elapsed_s": elapsed, "window_start_s": elapsed.map(|t| t - period.as_secs_f64()), "events_fired": next, "targets": targets,
            "ticks": ticks, "sends": sends})
    }
}

/// The loose bodies of constructions, each awake or asleep.
pub(super) type LoosePieces<'w, 's> =
    Query<'w, 's, (&'static Piece, Has<Sleeping>), With<crate::debris::DebrisPiece>>;

/// One construction's loose bodies by rest state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rest {
    awake: usize,
    sleeping: usize,
}

/// Only physical loose bodies own matter; replicated pose carriers repeat metadata.
fn rest_counts(pieces: &LoosePieces) -> BTreeMap<u16, Rest> {
    let mut rest = BTreeMap::<u16, Rest>::new();
    for (piece, sleeping) in pieces {
        let counts = rest.entry(piece.construction).or_default();
        if sleeping {
            counts.sleeping += 1;
        } else {
            counts.awake += 1;
        }
    }
    rest
}

pub(super) fn install(app: &mut App) -> Result<(), LeverError> {
    let Some(text) = env_text(LEVER)? else {
        return Ok(());
    };
    install_value(app, &text)
}

fn install_value(app: &mut App, text: &str) -> Result<(), LeverError> {
    let (recipe, event_ticks) = Recipe::parse(text)?;
    app.insert_resource(Loadtest {
        recipe,
        event_ticks,
        state: RunState::AwaitingAdmission,
        trace: Trace::default(),
        stillness: Stillness::default(),
    })
    .add_systems(
        FixedUpdate,
        (
            start
                .after(super::server::BattleCycle)
                .before(crate::command::HoldCommands),
            // The `BattleCycle -> drive` and `start -> drive` edges declare intent already
            // implied by `GameplaySet`.
            drive
                .in_set(GameplaySet)
                .after(super::server::BattleCycle)
                .after(start),
        ),
    );
    Ok(())
}

#[cfg(test)]
pub(super) fn admitted_fixture(app: &mut App, tanks: usize) {
    install_value(
        app,
        &format!(r#"{{"tanks":{tanks},"events":[{{"at_s":1000000,"instances":["fixture"]}}]}}"#),
    )
    .unwrap();
    app.world_mut().resource_mut::<Loadtest>().state = RunState::AwaitingCombat {
        targets: vec![Vec::new()],
    };
    app.init_resource::<Record>();
}

/// Open the recorder before commands, once the admitted population stands in combat.
/// The server script reads this start, so its tick zero and the recorder's first row share a tick.
pub(super) fn start(mut load: ResMut<Loadtest>, tanks: TankCensus, battles: Query<&BattleState>) {
    let Loadtest { recipe, state, .. } = &mut *load;
    if let RunState::AwaitingCombat { targets } = state {
        // Population/combat may still be arriving; the runner bounds that wait.
        if tanks.held() != recipe.tanks || !battles.iter().any(|battle| battle.is_combat()) {
            return;
        }
        *state = RunState::Running {
            started: Instant::now(),
            targets: std::mem::take(targets),
            next: 0,
            tick: 0,
        };
        println!("loadtest {}", json!({"started": true, "recipe": recipe}));
    }
}

fn drive(
    mut load: ResMut<Loadtest>,
    battle: Query<&BattleState>,
    constructions: Query<(Entity, &MapInstance, &Transform, &Breakage), With<Body>>,
    volumes: Query<(Entity, &ChildOf, &Element), With<BallisticVolume>>,
    record: Res<Record>,
    mut commands: Commands,
) {
    let Loadtest {
        recipe,
        event_ticks,
        state,
        ..
    } = &mut *load;
    if matches!(state, RunState::AwaitingAdmission) {
        // GameplaySet opens only after map admission: resolve operator IDs at its first tick.
        let mut targets = Vec::with_capacity(recipe.events.len());
        for event in &recipe.events {
            let mut resolved = Vec::with_capacity(event.instances.len());
            for id in &event.instances {
                let (root, identity, pose, body) = constructions
                    .iter()
                    .find(|(_, identity, ..)| identity.id == *id)
                    .unwrap_or_else(|| {
                        super::harness::refuse_start(LeverError::invalid(
                            LEVER,
                            id,
                            "a destructible map construction ID",
                        ))
                    });
                let supports = supports(body);
                if supports.is_empty()
                    || body
                        .kind
                        .asset
                        .anchors
                        .iter()
                        .any(|a| !body.kind.layout.chunks.contains(&a.chunk))
                {
                    super::harness::refuse_start::<()>(LeverError::invalid(
                        LEVER,
                        id,
                        "a construction whose ground supports are all breakable",
                    ));
                }
                let lines = felling_lines(&identity.id, root, pose, body, &supports, &volumes);
                assert!(
                    !lines.is_empty(),
                    "admitted anchored construction has breakable supports"
                );
                resolved.push(Target { root, lines });
            }
            targets.push(resolved);
        }
        *state = RunState::AwaitingCombat { targets };
    }
    // Admission resolves targets in GameplaySet; the next early start pass owns the clock.
    if !matches!(state, RunState::Running { .. }) {
        return;
    }
    let combat = battle.iter().any(|battle| battle.is_combat());
    if !combat {
        super::harness::refuse_start::<()>(LeverError::invalid(
            LEVER,
            "Battle ended",
            "one uninterrupted combat; shorten the observation/schedule",
        ));
    }
    let RunState::Running {
        started,
        targets,
        next,
        tick,
    } = state
    else {
        unreachable!("pending admission returns before event dispatch");
    };
    let elapsed = started.elapsed().as_secs_f64();
    while let Some(event) = recipe.events.get(*next) {
        if *tick < event_ticks[*next].raw() {
            break;
        }
        // File order defines the cross-owner effect order. Every event due now is queued before
        // the normal FixedPostUpdate deposit consumer, so simultaneous breaks share one tick.
        for target in std::mem::take(&mut targets[*next]) {
            let (_, identity, _, _) = constructions
                .get(target.root)
                .expect("the current world retains each admitted construction root");
            if record
                .entries
                .iter()
                .any(|entry| entry.construction == identity.ordinal)
            {
                super::harness::refuse_start::<()>(LeverError::invalid(
                    LEVER,
                    &identity.id,
                    "a scheduled target untouched before its event; choose another map ID",
                ));
            }
            fell(&mut commands, target.lines);
        }
        println!(
            "loadtest {}",
            json!({"event": next, "at_s": event.at_s, "row": *tick + 1, "actual_s": elapsed, "instances": event.instances})
        );
        *next += 1;
    }
    *tick += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::battle::BattlePhase;

    /// Operators rely on per-instance rest counts excluding repeated network metadata and
    /// retaining awake and sleeping authority bodies, even when an island mixes targets.
    #[test]
    fn resting_census_counts_only_physical_groups_by_construction() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        // Fixture: two constructions, one awake group, two sleeping groups and one pose carrier.
        let piece = |construction| Piece {
            construction,
            chunks: vec![0],
            born: 0,
            retired: None,
        };
        world.spawn((piece(1), crate::debris::DebrisPiece));
        world.spawn((piece(1), crate::debris::DebrisPiece, Sleeping));
        world.spawn((piece(2), crate::debris::DebrisPiece, Sleeping));
        world.spawn(piece(1));
        let counts = world
            .run_system_once(|pieces: LoosePieces| rest_counts(&pieces))
            .unwrap();
        let rest = |awake, sleeping| Rest { awake, sleeping };
        assert_eq!(counts, BTreeMap::from([(1, rest(1, 1)), (2, rest(0, 1))]));
    }

    /// `scripts/aws/drive_price.py` reads a tank row by these keys, units and signs: velocity along
    /// the hull's forward axis (negative reversing), `still_ticks` counted from the pose the hull
    /// last moved visibly from, translation plus angle times its bounding radius, and `lost`, the
    /// server's shuttle's word on this tank: false with no server drive and under a drive that never
    /// drove it, true once its shuttle has lost it. Mutants comparing each tick with the last,
    /// dropping the angle term, or sizing the radius without the offset collider read the last two
    /// ticks still; one writing `lost` false always misses the lost tank; one reading another
    /// tank's driver reports a tank the drive never drove as lost. `touches` names what this tank
    /// touches: a mutant dropping the tank from the test gives it another tank's house.
    #[test]
    fn a_tank_row_is_the_drive_readers_format() {
        use crate::net::contact_census::VISIBLE_MOTION_M as VISIBLE;
        use avian3d::prelude::{ColliderOf, RigidBody};
        use bevy::ecs::system::SystemState;
        let mut world = World::new();
        // Fixture: a hull facing +X, reversing, with one 2 m box 3 m to its side.
        let facing = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
        let body = world
            .spawn((
                Tank,
                RigidBody::Dynamic,
                GlobalTransform::IDENTITY,
                CombatantId(7),
                Position(Vec3::new(1.0, 2.0, 3.0)),
                Rotation(facing),
                LinearVelocity(Vec3::new(-2.0, 0.0, 0.0)),
                TankCommand {
                    throttle: -1.0,
                    steer: 0.5,
                    ..default()
                },
            ))
            .id();
        // Avian's attach hook places the collider in its body's frame from both global transforms.
        world.spawn((
            Collider::cuboid(2.0, 2.0, 2.0),
            GlobalTransform::from_xyz(3.0, 0.0, 0.0),
            ColliderTransform::default(),
            ColliderOf { body },
        ));
        // Fixture: this tank at one house, and another tank at a second.
        let mut house = |id: &str, ordinal| {
            let id = id.to_owned();
            world.spawn((Body, MapInstance { id, ordinal })).id()
        };
        let (own, others) = (house("own", 0), house("others", 1));
        let mut contacts = ContactTick::default();
        contacts.tank_standing = vec![(body, own), (own, others)];
        let radius = Vec3::new(4.0, 1.0, 1.0).length();
        let mut state = SystemState::<Tanks>::new(&mut world);
        let mut stillness = Stillness::default();
        let mut row = |world: &mut World, at: Vec3, rotation: Quat| {
            world
                .entity_mut(body)
                .insert((Position(at), Rotation(rotation)));
            let rows = tank_rows(&state.get(world).unwrap(), &contacts, &mut stillness);
            assert_eq!(rows.len(), 1, "one tank, one row");
            serde_json::to_value(&rows[0]).unwrap()
        };
        let at = Vec3::new(1.0, 2.0, 3.0);
        let first = row(&mut world, at, facing);
        assert_eq!(
            (first.as_object().unwrap().keys())
                .map(String::as_str)
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([
                "combatant",
                "at_m",
                "forward_m_s",
                "still_ticks",
                "drive",
                "lost",
                "touches"
            ])
        );
        assert_eq!(first["combatant"], 7);
        assert_eq!(first["at_m"], json!([1.0, 2.0, 3.0]));
        assert!(
            (first["forward_m_s"].as_f64().unwrap() + 2.0).abs() < 1e-5,
            "{first}"
        );
        assert_eq!(first["drive"], json!([-1.0, 0.5]));
        assert_eq!(first["lost"], false);
        assert_eq!(first["touches"], json!(["own"]));
        let step = Vec3::X * 0.6 * VISIBLE;
        let turned = facing * Quat::from_rotation_y(1.2 * VISIBLE / radius);
        let still: Vec<_> = [
            (at, facing),
            (at + step, facing),
            (at + 2.0 * step, facing),
            (at + 2.0 * step, turned),
        ]
        .into_iter()
        .map(|(at, rotation)| row(&mut world, at, rotation)["still_ticks"].clone())
        .collect();
        assert_eq!(first["still_ticks"], 0);
        assert_eq!(still, [json!(1), json!(2), json!(0), json!(0)]);
        let other = world.spawn_empty().id();
        world.insert_resource(crate::net::harness::ServerDrive::lost_fixture(other));
        assert_eq!(row(&mut world, at, facing)["lost"], false, "never driven");
        world.insert_resource(crate::net::harness::ServerDrive::lost_fixture(body));
        assert_eq!(row(&mut world, at, facing)["lost"], true, "lost");
    }

    /// A recorded run goes on past a parting: its population and its rows are the tanks combatants
    /// hold, which a respawn leaves as many, and the tank left behind is priced by a number of its
    /// own. A mutant counting it with the rest stops the server at the first respawn, and
    /// `scripts/perf/collapse.py` refuses the run for a population that grew.
    #[test]
    fn a_recorded_run_counts_a_parted_tank_apart() {
        use crate::cost::stages::{WORK_COUNT, WORK_NAMES};
        use crate::net::ram::{Census, tests as ram};
        use avian3d::prelude::{ColliderOf, RigidBody};
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        install_value(
            &mut app,
            r#"{"tanks":1,"events":[{"at_s":0,"instances":["a"]}]}"#,
        )
        .unwrap();
        let world = app.world_mut();
        ram::init_census(world);
        world.resource_mut::<Loadtest>().state = RunState::Running {
            started: Instant::now(),
            targets: Vec::new(),
            next: 1,
            tick: 0,
        };
        let [left, _] = [1, 2].map(|combatant| {
            let body = world
                .spawn((
                    Tank,
                    RigidBody::Dynamic,
                    GlobalTransform::IDENTITY,
                    CombatantId(combatant),
                    Position::default(),
                    Rotation::default(),
                    TankCommand::default(),
                ))
                .id();
            world.spawn((
                Collider::cuboid(2.0, 2.0, 2.0),
                GlobalTransform::IDENTITY,
                ColliderTransform::default(),
                ColliderOf { body },
            ));
            body
        });
        world.entity_mut(left).remove::<CombatantId>();
        world
            .run_system_once(
                |mut census: Census, mut load: ResMut<Loadtest>, tanks: Tanks| {
                    let sample = ram::idle_sample(&mut census);
                    let counts = NamedCounts::new(&WORK_NAMES, [0; WORK_COUNT]);
                    load.record(
                        sample,
                        counts,
                        ContactTick::default(),
                        |contacts, stillness| tank_rows(&tanks, contacts, stillness),
                    )
                    .expect("a running workload records its ticks");
                },
            )
            .unwrap();
        let (ticks, _) = world.resource_mut::<Loadtest>().trace.drain();
        let ticks = serde_json::to_value(ticks).unwrap();
        assert_eq!(ticks[0]["tanks"], 1);
        assert_eq!(ticks[0]["parted_tanks"], 1);
        let rows = ticks[0]["tanks_at"].as_array().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["combatant"], 2);
    }

    /// The trace reader numbers match ticks from combat admission: a tick before the workload
    /// clock starts takes no row and owns no send, and the first admitted row is tick 1.
    #[test]
    fn tick_trace_starts_at_admission() {
        use crate::cost::stages::{WORK_COUNT, WORK_NAMES};
        let mut app = App::new();
        install_value(
            &mut app,
            r#"{"tanks":1,"events":[{"at_s":0,"instances":["a"]}]}"#,
        )
        .unwrap();
        let mut load = app.world_mut().resource_mut::<Loadtest>();
        let counts = || NamedCounts::new(&WORK_NAMES, [0; WORK_COUNT]);
        let contacts = crate::net::contact_census::ContactTick::default();
        assert!(
            load.record(TickSample::idle(), counts(), contacts.clone(), |_, _| {
                Vec::new()
            })
            .is_none()
        );
        load.trace.send(1.0);
        load.state = RunState::Running {
            started: Instant::now(),
            targets: Vec::new(),
            next: 1,
            tick: 0,
        };
        assert!(
            load.record(TickSample::idle(), counts(), contacts, |_, _| Vec::new())
                .is_some()
        );
        let (ticks, sends) = load.trace.drain();
        let ticks = serde_json::to_value(ticks).unwrap();
        assert_eq!(ticks.as_array().unwrap().len(), 1);
        assert_eq!(ticks[0]["tick"], 1);
        assert_eq!(ticks[0]["events_fired"], 1);
        assert!(sends.is_empty());
    }

    /// Two drives of one workload fell a target on the same tick only if its time is read on the
    /// recorder's tick clock: `scripts/aws/drive_price.py session-read` pairs drives tick by
    /// tick and refuses a pair whose worlds differ. The wall clock here runs far ahead of the
    /// ticks, as a start's catch-up leaves it behind them; reading it fires both events at once.
    #[test]
    fn events_fire_on_the_first_recorder_tick_at_or_after_their_time() {
        use bevy::ecs::system::RunSystemOnce;
        let mut app = App::new();
        // Fixture: one time inside the first tick and one on the second tick's start.
        let dt = crate::sim_tick::SIM_STEP.dt_f64();
        install_value(
            &mut app,
            &format!(
                r#"{{"tanks":1,"events":[{{"at_s":{},"instances":["a"]}},{{"at_s":{},"instances":["b"]}}]}}"#,
                0.3 * dt,
                2.0 * dt
            ),
        )
        .unwrap();
        app.init_resource::<Record>();
        app.world_mut().spawn(BattleState {
            phase: BattlePhase::Combat {
                ends_at: crate::sim_tick::SimTick::new(1000),
                late_join: super::super::battle::LateJoin::Closed,
            },
            ..default()
        });
        app.world_mut().resource_mut::<Loadtest>().state = RunState::Running {
            started: Instant::now()
                .checked_sub(std::time::Duration::from_secs(10))
                .expect("a clock ten seconds into its epoch"),
            targets: vec![Vec::new(), Vec::new()],
            next: 0,
            tick: 0,
        };
        let fired: Vec<usize> = (0..4)
            .map(|_| {
                app.world_mut().run_system_once(drive).unwrap();
                let RunState::Running { next, .. } = app.world().resource::<Loadtest>().state
                else {
                    panic!("a running workload stays running");
                };
                next
            })
            .collect();
        assert_eq!(fired, [0, 1, 2, 2]);
    }

    /// Operators rely on an exact recipe: malformed timing, reused targets and unknown fields
    /// must refuse instead of silently changing the requested concurrency, and a time the tick
    /// clock cannot count is refused with the clock's own reason.
    #[test]
    fn recipes_refuse_ambiguous_or_malformed_workloads() {
        let good = r#"{"tanks":6,"events":[{"at_s":1,"instances":["a","b"]}]}"#;
        assert_eq!(Recipe::parse(good).unwrap().0.events[0].instances.len(), 2);
        for bad in [
            good.replace("\"tanks\":6", "\"tanks\":0"),
            good.replace("\"at_s\":1", "\"at_s\":-1"),
            good.replace("\"a\",\"b\"", "\"a\",\"a\""),
            good.replace("\"tanks\":6", "\"tanks\":6,\"typo\":1"),
        ] {
            assert!(Recipe::parse(&bad).is_err(), "{bad}");
        }
        let horizon = Recipe::parse(&good.replace("\"at_s\":1", "\"at_s\":1e12"))
            .unwrap_err()
            .to_string();
        let cause = TickSpan::from_secs(1e12).unwrap_err().to_string();
        assert!(horizon.contains(&cause), "{horizon}");
    }

    /// The game's destruction instrument must wait for population and combat, then feed the
    /// production deposit/law/launch path. Two independently placed columns lose support in one
    /// authority tick, on a clock that advances a tick each fixed step as the server's does.
    /// Mutants: removing the installed producer or its observer; a producer that leaves an event's
    /// later breaks to a later tick.
    #[test]
    fn admitted_simultaneous_breaks_reach_the_production_ledger() {
        use avian3d::prelude::Gravity;
        use bevy::time::TimeUpdateStrategy;

        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::transform::TransformPlugin,
            AssetPlugin::default(),
            crate::offline_physics(),
            crate::construction::breakage::sim_plugin,
            crate::debris::sim_plugin,
            crate::contact_transfer::sim_plugin,
            crate::ballistics::mount_march_probe,
        ))
        .init_asset::<Mesh>()
        .init_resource::<crate::ShotClock>()
        // Fixture: the server's clock, a tick each fixed step: lightyear's timeline advances in
        // `FixedFirst`, and `net::protocol::publish_shot_clock` publishes it before gameplay.
        .add_systems(FixedFirst, |mut clock: ResMut<crate::ShotClock>| {
            clock.0 = clock.0.after(crate::sim_tick::TickSpan::ONE);
        })
        .insert_resource(Gravity::ZERO)
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            crate::sim_tick::SIM_STEP.timestep,
        ));
        install_value(
            &mut app,
            r#"{"tanks":1,"events":[{"at_s":0,"instances":["a","b"]}]}"#,
        )
        .unwrap();
        super::super::test_harness::finish(&mut app);
        let kind = crate::construction::tests::column_construction();
        for (ordinal, id) in [(0, "a"), (1, "b")] {
            // Fixture: separated columns above the map, using the fixture's admitted unit scale.
            crate::construction::spawn(
                &mut app.world_mut().commands(),
                &kind,
                MapInstance {
                    id: id.into(),
                    ordinal,
                },
                Isometry3d::from_translation(Vec3::new(f32::from(ordinal) * 10.0, 1000.0, 0.0)),
                crate::construction::breakage::Site::Level,
            );
        }
        app.world_mut().flush();
        let battle = app.world_mut().spawn(BattleState::default()).id();
        app.update();
        app.update();
        assert!(
            matches!(
                app.world().resource::<Loadtest>().state,
                RunState::AwaitingCombat { .. }
            ),
            "no tanks cannot start a workload"
        );
        app.world_mut().spawn((Tank, CombatantId(1)));
        app.update();
        assert!(
            matches!(
                app.world().resource::<Loadtest>().state,
                RunState::AwaitingCombat { .. }
            ),
            "waiting is not combat"
        );
        app.world_mut().entity_mut(battle).insert(BattleState {
            phase: BattlePhase::Combat {
                ends_at: crate::sim_tick::SimTick::new(1000),
                late_join: super::super::battle::LateJoin::Closed,
            },
            ..default()
        });
        app.update();
        assert!(matches!(
            app.world().resource::<Loadtest>().state,
            RunState::Running { next: 1, .. }
        ));
        // A tick more, so a break left to a later tick reaches the ledger.
        app.update();
        let mut constructions = app
            .world_mut()
            .query_filtered::<(&MapInstance, &Breakage), With<Body>>();
        let record = app.world().resource::<Record>();
        let expected: BTreeSet<_> = (0..kind.asset.chunks.len())
            .filter(|&c| !kind.asset.anchors.iter().any(|a| a.chunk as usize == c))
            .map(|c| c as u16)
            .collect();
        let mut ticks = BTreeSet::new();
        for ordinal in [0, 1] {
            let (_, body) = constructions
                .iter(app.world())
                .find(|(id, _)| id.ordinal == ordinal)
                .unwrap();
            let mut shape = crate::construction::breakage::Shape::intact(&kind.layout);
            for entry in record
                .entries
                .iter()
                .filter(|entry| entry.construction == ordinal)
            {
                ticks.insert(entry.tick);
                shape.apply(entry.event, &kind.layout);
            }
            shape.derive_departures(&kind.layout, &body.live, ordinal);
            let fallen = shape
                .fate
                .iter()
                .enumerate()
                .filter(|(_, fate)| **fate == crate::construction::fracture::Fate::Fallen)
                .map(|(c, _)| kind.layout.chunks[c] as u16)
                .collect::<BTreeSet<_>>();
            assert_eq!(
                fallen, expected,
                "the producing update must publish causes for every unsupported chunk to depart"
            );
        }
        assert_eq!(
            ticks.len(),
            1,
            "concurrent breaks must share one authority tick"
        );
    }
}
