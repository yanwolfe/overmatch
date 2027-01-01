//! Server-simulated pieces at rest, in the game's environment destruction (game state only): the
//! one rule every loose piece follows: a construction's fallen chunks ([`crate::construction::breakage`]),
//! and the debris stress lever's fixture fragments (`net::debris_stress`). The authority
//! alone simulates a piece; a replica draws it at the pose the network carries. A piece is a body
//! with [`DebrisPiece`]; its colliders are the body's own ([`RigidBodyColliders`]). Paths below
//! are under `vendor/avian3d-0.8.0-overmatch/src/`.
//!
//! REST IS AVIAN'S ISLAND SLEEP. A piece is a dynamic body from spawn to retirement. Avian 0.8
//! links dynamic bodies through touching contacts into islands and puts an island to sleep once
//! every member has passed its rest test for `TimeToSleep`: either both velocity thresholds pass or
//! kinetic energy per mass is below the linear rest-speed energy (see the vendor's
//! `OVERMATCH_PATCH.md`). A sleeping body leaves the solver and keeps its mass, so what touches it
//! next meets finite mass. Its pairs with bodies that rest or cannot move, touching or not, leave
//! the narrow phase until it wakes (`dynamics/solver/islands/sleeping.rs`, `SleepIslands`); what
//! that costs a struck or pushed piece is the construction design's to say
//! (`.agents/docs/design/construction-destruction.md`, "Rubble settlement and the cap"). An awake
//! body that starts touching a sleeping one queues its island's wake at solver start
//! (`dynamics/solver/plugin.rs`, `apply_contact_status_changes`). An island sleeps whole: a piece
//! touching an awake body that is no piece (a driven tank) shares its island and stays awake while
//! it touches, with every piece that touches it in turn. A tank's belts set their forces with
//! `Forces::non_waking` (`dynamics/rigid_body/forces/query_data.rs`); its pass alone judges whether
//! it rests (`track::contact`, Close), so a parked tank rests with its pile whatever carries it,
//! and drive demand or a drivetrain step that no longer holds its belts ends that rest
//! (`track::sim::wake_driven_tanks`, and Close).
//!
//! THE WAKES A SUPPORT OWES. A construction chunk turned to dust must not leave a piece hanging.
//! Avian wakes what sleeps on a collider that stops holding it. One that goes, is disabled or turns
//! sensor, or whose body goes, is disabled or switches type, loses its pairs
//! (`collision/narrow_phase/mod.rs`, `remove_collider_on`, `remove_body_on`), and the next step,
//! before its broad phase, wakes the island of each that touched (`dynamics/solver/plugin.rs`,
//! `apply_contact_status_changes` in `PhysicsStepSystems::First`). The game owes three more:
//! * a support that joins another body: [`crate::collider_rehome`] disables and enables the
//!   collider, which drops its pairs, so that rule is this wake too;
//! * a support that changes in place ([`wake_on_static_moved`]: a collider of a static body or of
//!   none re-posed, by its own [`Position`] or [`Rotation`] or by its body's, reshaped or
//!   re-layered) keeps its pairs. The rule reads it inside the step before the broad phase, while
//!   the last step's pairs still stand. It relies on the game-owned child-pose writer
//!   (`avian_ext::child_poses`) writing a child collider's pose only when its bits change, and on
//!   avian rescaling a collider only when its scale changes (`collision/collider/backend.rs`,
//!   `update_collider_scale`): a writer that rewrote either every step would wake every sleeper
//!   touching a construction every step;
//! * a resting tank's sampled support is no collider pair, so the game answers every way it can
//!   change ([`Rest::support_changed`]; [`wake_on_collider_lost`], [`wake_on_body_lost`] and
//!   [`wake_on_static_moved`]).
//!
//! Crushed rubble that rises under a sleeping body changes its support too, and wakes it in the
//! pour ([`crate::fill`]).
//!
//! A moving support needs none of these: a tank's pass never finds it at rest on one, and a body
//! it carries through a pair shares its island.
//!
//! A piece remains simulated until it crosses the admitted play-area floor, where the authority
//! logs its speed, or lies crushed on the ground ([`press`]). Either retires it the one way:
//! construction chunks publish dust, or what they were crushed to and where, and a retirement tick
//! for the shared presentation cursor. The rubble of a crushed one stands from the same step on
//! ([`crate::fill`]). A tank crossing the floor is a broken containment invariant.
//!
//! HOW MANY CONSTRUCTION PIECES (DERIVED from `construction::breakage`): a chunk leaves its construction at most once
//! and every split partitions its owned chunks, so live construction bodies never exceed the map's
//! breakable chunks. The construction design owns the retained carriers' bound and the split model.
//! Awake pieces are the ones in the solver. A sleeping piece's own per-tick cost is unpriced; a
//! hosted drive prices the pile under resting tanks (`scripts/aws/drive/e3-park-on.json`).

pub(crate) mod crumble;
pub(crate) mod launch;
pub(crate) mod press;

use avian3d::prelude::*;
use bevy::prelude::*;

use crate::construction::breakage::Lay;
use crate::fill::{Crush, Pours};
use crate::track::contact::Rest;

/// Shared environment presentation cursor. A replica waits until its interpolation timeline
/// is synchronized; an authority or a tank-less view fixture owns an explicit tick cursor.
#[derive(Resource, Debug, Clone, Copy)]
pub(crate) enum PresentationClock {
    Waiting,
    At { tick: u32, overstep: f64 },
}
impl Default for PresentationClock {
    fn default() -> Self {
        // Offline view fixtures start at the explicit zero cursor; the replica adapter installs
        // Waiting before its first update, and only a synchronized server cursor can replace it.
        Self::At {
            tick: 0,
            overstep: 0.0,
        }
    }
}
impl PresentationClock {
    pub(crate) fn since(self, since: u32) -> Option<f64> {
        match self {
            Self::Waiting => None,
            Self::At { tick, overstep } => {
                Some(f64::from(tick.wrapping_sub(since) as i32) + overstep)
            }
        }
    }
}

/// What the construction pieces and the tanks did in one tick's step, as this machine draws it: told
/// once a step, as the [`PresentationClock`] enters it, whatever the frame rate. A step left out was
/// not seen.
#[cfg_attr(
    not(feature = "audio"),
    expect(dead_code, reason = "only the sound reads it")
)]
#[derive(Message, Clone, Debug)]
pub(crate) struct StepShown {
    /// The tick the step ends on.
    pub(crate) tick: u32,
    /// Every piece that moved in it; one not named here stood still.
    pub(crate) moved: Vec<Moved>,
    pub(crate) tanks: Vec<Drove>,
}

/// One tank's way through a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drove {
    pub(crate) tank: Entity,
    pub(crate) from: Isometry3d,
    pub(crate) to: Isometry3d,
    /// Its speed at the start and at the end, m/s.
    pub(crate) mps: [f32; 2],
}

/// One piece's way through a step. A pose is its body's: the origin is the centre of mass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Moved {
    pub(crate) piece: Entity,
    pub(crate) from: Isometry3d,
    pub(crate) to: Isometry3d,
}

impl Moved {
    /// `None` for a piece that stood still.
    pub(crate) fn of(piece: Entity, from: Isometry3d, to: Isometry3d) -> Option<Self> {
        (from != to).then_some(Self { piece, from, to })
    }
}

/// A piece body under the rule. A piece spawns dynamic with it, at its whole strength.
#[derive(Component, Clone, Copy, Debug)]
#[require(press::Strength)]
pub(crate) struct DebrisPiece;

/// The sleeping bodies a support that changed in place carries (module doc).
#[derive(bevy::ecs::system::SystemParam)]
struct Carried<'w, 's> {
    contacts: Res<'w, ContactGraph>,
    sleeping: Query<'w, 's, (), With<Sleeping>>,
    rest: Rest<'w, 's>,
}

impl Carried<'_, '_> {
    /// Wake every sleeping body `collider` carries. Removing `Sleeping` wakes its island (avian's
    /// `wake_on_remove_sleeping` hook).
    fn wake(&self, collider: Entity, commands: &mut Commands) {
        for edge in self.contacts.contact_edges_with(collider) {
            if !edge.is_touching() {
                continue;
            }
            for body in [edge.body1, edge.body2].into_iter().flatten() {
                if self.sleeping.contains(body) {
                    commands.entity(body).try_remove::<Sleeping>();
                }
            }
        }
        self.rest.support_changed(collider, commands);
    }
}

/// A collider that goes, is disabled or turns sensor: the resting tanks whose sampled support
/// stands on it wake (module doc).
fn wake_on_collider_lost<E: EventPattern<Event: EntityEvent>>(
    lost: On<E>,
    rest: Rest,
    mut commands: Commands,
) {
    rest.support_changed(lost.event_target(), &mut commands);
}

/// A body that switches type or is disabled: the resting tanks whose sampled support stands on any
/// of its colliders wake (module doc). A body without attached colliders carries nothing.
fn wake_on_body_lost<E: EventPattern<Event: EntityEvent>>(
    lost: On<E>,
    bodies: Query<&RigidBodyColliders>,
    rest: Rest,
    mut commands: Commands,
) {
    for collider in bodies.get(lost.event_target()).into_iter().flatten() {
        rest.support_changed(collider, &mut commands);
    }
}

/// Every collider of a static body or of none re-posed, reshaped or re-layered since the last step:
/// every sleeping body it carries wakes (module doc). The parallel pass dispatches every step
/// whatever it finds (bevy_ecs 0.20.1 `QueryParIter`): MEASURED on the M4 server with nothing
/// changed, 9 to 13 µs more per tick in the physics schedule's own systems than a serial scan
/// (one tank parked on a pile and on flat ground); unmeasured on the hosted allocation.
fn wake_on_static_moved(
    changed: Query<
        (Entity, Option<&ColliderOf>),
        (
            With<Collider>,
            Or<(
                Changed<Position>,
                Changed<Rotation>,
                Changed<Collider>,
                Changed<CollisionLayers>,
            )>,
        ),
    >,
    bodies: Query<&RigidBody>,
    carried: Carried,
    commands: ParallelCommands,
) {
    changed.par_iter().for_each(|(collider, of)| {
        // A collider with no body is static to the solver, and the belt's sampling reads it as
        // one (`track::contact::rubble::RubbleQuery`); a moving body's colliders move with it.
        if of.is_none_or(|of| bodies.get(of.body).is_ok_and(RigidBody::is_static)) {
            commands.command_scope(|mut commands| carried.wake(collider, &mut commands));
        }
    });
}

/// Why a piece leaves the simulation.
enum Cause {
    /// It fell below the play area's floor: its height, m, and speed, m/s.
    Floor { height: f32, speed: f32 },
    /// A press did the work that crushes its one chunk, which lies on the ground ([`press`]).
    Crushed(Lay, Crush),
}

struct Retirement {
    entity: Entity,
    cause: Cause,
    /// The construction and the chunks it was, where it was a construction's.
    piece: Option<(u16, Vec<u16>)>,
}

/// The game's destruction model: a piece leaves once, whatever takes it: no escaped piece falls
/// forever, and a crushed chunk gives way to its rubble. Below the floor it leaves by the floor,
/// crushed or not: nobody sees what lies there. Independent bodies prepare their departures in
/// parallel; the rubble is poured, and ledger entries, carrier retirement and body removal commit
/// together, in entity order.
///
/// Every law that reads a step's contacts sees the bodies that made them: the step's contact
/// reading names a retiring piece's colliders, and a piece it struck is owed that side's material
/// ([`crumble`]). So the commit follows the laws ([`sim_plugin`]), and a piece below the floor
/// meets that tick's march and laws once more. It precedes the splits: a retiring piece the laws
/// also split leaves no children, its chunks being dust here.
fn retire(
    map: Res<crate::map::MapManifest>,
    pieces: Query<
        (
            Entity,
            (&Position, &Rotation),
            &LinearVelocity,
            &press::Strength,
            Option<&crate::construction::breakage::Piece>,
            Option<&crate::construction::breakage::Breakage>,
        ),
        With<DebrisPiece>,
    >,
    transfers: Res<crate::contact_transfer::ContactTransfers>,
    layers: Query<&CollisionLayers>,
    clock: Option<Res<crate::ShotClock>>,
    mut pours: Pours,
    mut commands: Commands,
) {
    use crate::construction::breakage::{Entry, Event, Record, RetirePiece};
    let floor = map.play_area.floor_m();
    // Clockless analytical fixtures publish at their explicit zero cursor.
    let tick = clock.as_deref().map_or(0, |clock| clock.0.raw());
    let mut departures = bevy::utils::Parallel::<Vec<Retirement>>::default();
    pieces.par_iter().for_each(
        |(entity, (at, turn), velocity, strength, piece, breakage)| {
            let cause = if at.y < floor {
                Cause::Floor {
                    height: at.y,
                    speed: velocity.length(),
                }
            } else if strength.crushed() && press::lies_on_ground(&transfers, entity, &layers) {
                let (piece, breakage) =
                    (piece.zip(breakage)).expect("a press crushes a construction's chunk");
                // A crushed piece is its one chunk, so its body's origin is the chunk's centroid.
                let lay = Lay::of(at.0, turn.0);
                Cause::Crushed(lay, breakage.crush(usize::from(piece.chunks[0]), lay))
            } else {
                return;
            };
            departures.scope(|departures| {
                departures.push(Retirement {
                    entity,
                    cause,
                    piece: piece.map(|piece| (piece.construction, piece.chunks.clone())),
                });
            });
        },
    );
    let mut departures: Vec<_> = departures.drain().collect();
    departures.sort_unstable_by_key(|departure| departure.entity);
    if departures.is_empty() {
        return;
    }
    for departure in &departures {
        if let Cause::Floor { height, speed } = departure.cause {
            warn!(piece = %departure.entity, speed_mps = speed, height_m = height,
                floor_m = floor, "debris: retiring piece below the play-area floor");
        }
    }
    let crushes: Vec<_> = (departures.iter())
        .filter_map(|departure| match &departure.cause {
            Cause::Crushed(_, crush) => Some((departure.entity, crush)),
            Cause::Floor { .. } => None,
        })
        .collect();
    let mut levels = pours.pour(&crushes, &mut commands).into_iter();
    let mut entries = Vec::new();
    for departure in &departures {
        let crushed = match departure.cause {
            Cause::Crushed(lay, _) => Some((lay, levels.next().expect("each crush has a level"))),
            Cause::Floor { .. } => None,
        };
        let Some((construction, chunks)) = &departure.piece else {
            continue; // The debris stress lever's, which no record names.
        };
        entries.extend(chunks.iter().map(|&chunk| Entry {
            construction: *construction,
            event: match crushed {
                Some((lay, level)) => Event::Crushed(chunk, lay, level),
                None => Event::Dust(chunk, [0; 3]),
            },
            tick,
        }));
    }
    commands.queue(move |world: &mut World| {
        if !entries.is_empty() {
            world.resource_mut::<Record>().entries.extend(entries);
        }
        for departure in departures {
            if departure.piece.is_some() {
                world.trigger(RetirePiece {
                    entity: departure.entity,
                    tick,
                });
            }
            assert!(
                world.despawn(departure.entity),
                "this system owns each selected live piece until retirement"
            );
        }
    });
}

fn assert_tanks_above_floor(
    map: Res<crate::map::MapManifest>,
    tanks: Query<(Entity, &Position), With<crate::tank::Tank>>,
) {
    let floor = map.play_area.floor_m();
    tanks.par_iter().for_each(|(tank, position)| {
        assert!(position.y >= floor,
            "tank {tank} below play-area floor: y={} m, floor={floor} m; hull containment is broken", position.y);
    });
}

/// Mount the rule.
pub(crate) fn sim_plugin(app: &mut App) {
    // Without the belts' pass no tank samples a support, and the index stays empty.
    crate::track::contact::mount_rest(app);
    // Without the press nothing is crushed, and its reading stays empty.
    app.init_resource::<crate::contact_transfer::ContactTransfers>()
        .add_plugins(crate::fill::plugin)
        .init_resource::<crate::map::MapManifest>()
        .add_observer(wake_on_collider_lost::<Remove<ColliderMarker>>)
        .add_observer(wake_on_collider_lost::<Add<ColliderDisabled>>)
        .add_observer(wake_on_collider_lost::<Add<Sensor>>)
        // A switched type is an insert, which discards the old one and removes nothing.
        .add_observer(wake_on_body_lost::<Discard<RigidBody>>)
        .add_observer(wake_on_body_lost::<Add<RigidBodyDisabled>>)
        .add_systems(
            PhysicsSchedule,
            wake_on_static_moved
                .after(PhysicsStepSystems::First)
                .before(PhysicsStepSystems::BroadPhase),
        )
        .add_systems(
            FixedPostUpdate,
            (
                assert_tanks_above_floor.before(crate::state::SimPhase::ColliderPoses),
                // Ordered against the step (below) and publication directly, not only through the
                // laws' sets: the test fixtures `tests::settling` and `net::debris_stress`'s
                // `physics_app` mount no laws.
                retire
                    .after(crate::construction::breakage::LawSet)
                    .before(crate::construction::breakage::SplitSet)
                    .before(crate::state::SimPhase::Publish),
            )
                .after(PhysicsSystems::Writeback)
                .run_if(not(resource_exists::<crate::ClientReplica>)),
        );
}

#[cfg(test)]
mod tests {

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::Layer;

    /// The rule on avian, one owner timestep per update, gravity `gravity`.
    pub(super) fn settling(gravity: Vec3) -> App {
        let mut app = App::new();
        // Fixture: bounds enclose the analytical bodies independently of the selected map.
        app.insert_resource(crate::map::tests::fixture_manifest(4096.0, -1024.0, 2048.0));
        app.add_plugins((
            MinimalPlugins,
            bevy::transform::TransformPlugin,
            AssetPlugin::default(),
            crate::offline_physics(),
            // The server's rule for a collider that changes body, one of a support's wakes.
            crate::collider_rehome::plugin,
            sim_plugin,
        ))
        .init_asset::<Mesh>()
        .insert_resource(Gravity(gravity))
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            crate::sim_tick::SIM_STEP.timestep,
        ));
        crate::headless_test::finish_plugins(&mut app);
        app
    }

    /// The game's destruction model: an escaped piece leaves within one tick, publishes the
    /// chunks as dust, and retires its carrier at the authority tick. Replicas rely on both facts.
    #[test]
    fn a_piece_below_floor_retires_with_its_ledger_and_carrier_tick() {
        use crate::construction::breakage::{Entry, Event, Piece, Record, RetirePiece};
        #[derive(Resource, Default)]
        struct Retired(Vec<(Entity, u32)>);
        let mut app = settling(Vec3::ZERO);
        // Fixture: a checked map with construction ordinals, and an explicit authority tick.
        let map = crate::map::tests::construction_fixture_manifest();
        let floor = map.play_area.floor_m();
        app.insert_resource(map)
            .insert_resource(crate::ShotClock(crate::sim_tick::SimTick::new(7)))
            .init_resource::<Record>()
            .init_resource::<Retired>()
            .add_observer(|retired: On<RetirePiece>, mut log: ResMut<Retired>| {
                log.0.push((retired.entity, retired.tick));
            });
        app.update();
        let below = piece(&mut app, Vec3::new(0.0, floor - 1.0, 0.0));
        // Fixture: ordinal zero is a breakable construction; chunk zero belongs to this group.
        app.world_mut().entity_mut(below).insert((
            Piece {
                construction: 0,
                chunks: vec![0],
                born: 0,
                retired: None,
            },
            LinearVelocity(Vec3::new(3.0, 4.0, 0.0)),
        ));
        let at_floor = piece(&mut app, Vec3::new(3.0, floor, 0.0));
        let above = piece(&mut app, Vec3::new(6.0, floor + 1.0, 0.0));
        app.update();
        assert!(app.world().get_entity(below).is_err());
        assert!(app.world().get_entity(at_floor).is_ok());
        assert!(app.world().get_entity(above).is_ok());
        assert_eq!(
            app.world().resource::<Record>().entries,
            [Entry {
                construction: 0,
                event: Event::Dust(0, [0; 3]),
                tick: 7
            }]
        );
        assert_eq!(app.world().resource::<Retired>().0, [(below, 7)]);
    }

    /// The shared timeline, not a replica's local position, owns piece retirement.
    #[test]
    fn a_replica_waits_for_authority_below_the_floor() {
        let mut app = settling(Vec3::ZERO);
        app.init_resource::<crate::ClientReplica>();
        app.update();
        let floor = app
            .world()
            .resource::<crate::map::MapManifest>()
            .play_area
            .floor_m();
        let below = piece(&mut app, Vec3::new(0.0, floor - 1.0, 0.0));
        app.update();
        assert!(app.world().get_entity(below).is_ok());
    }

    /// The server relies on hull containment; a named tank escaping is a bug in every build.
    #[test]
    #[should_panic(expected = "below play-area floor")]
    fn a_tank_below_the_floor_is_a_containment_bug() {
        let mut app = settling(Vec3::ZERO);
        app.update();
        let floor = app
            .world()
            .resource::<crate::map::MapManifest>()
            .play_area
            .floor_m();
        app.world_mut()
            .spawn((crate::tank::Tank, Position(Vec3::Y * (floor - 1.0))));
        app.update();
    }

    /// The side of [`piece`]'s cube, m (fixture data).
    pub(super) const SIDE: f32 = 0.4;

    /// A [`SIDE`] cube piece at `at`, dynamic (fixture data).
    pub(super) fn piece(app: &mut App, at: Vec3) -> Entity {
        app.world_mut()
            .spawn((
                DebrisPiece,
                Position(at),
                Rotation::default(),
                RigidBody::Dynamic,
                Collider::cuboid(SIDE, SIDE, SIDE),
                ColliderDensity(1800.0),
                crate::construction::breakage::piece_layers(),
            ))
            .id()
    }

    /// A static 20 × 1 × 20 m slab whose top is at `top`.
    pub(super) fn slab(app: &mut App, top: f32) -> Entity {
        app.world_mut()
            .spawn((
                RigidBody::Static,
                Position(Vec3::new(0.0, top - 0.5, 0.0)),
                Collider::cuboid(20.0, 1.0, 20.0),
                CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
            ))
            .id()
    }

    /// Run until `body` sleeps, at most 10 s.
    pub(super) fn until_asleep(app: &mut App, body: Entity) {
        (0..crate::sim_tick::seconds(10))
            .find(|_| {
                app.update();
                app.world().get::<Sleeping>(body).is_some()
            })
            .expect("the body came to rest and slept within 10 s");
    }

    /// The same cube with no [`DebrisPiece`]: a launched turret's stand-in (fixture data).
    pub(super) fn other_body(app: &mut App, at: Vec3) -> Entity {
        let body = piece(app, at);
        app.world_mut().entity_mut(body).remove::<DebrisPiece>();
        body
    }

    /// `resting`, asleep on a support at 1 m that has just changed as `change` says: awake in the
    /// tick after, and fallen below the support's top within 16 more.
    pub(super) fn wakes_and_falls(app: &mut App, resting: Entity, change: &str) {
        app.update();
        assert!(
            app.world().get::<Sleeping>(resting).is_none(),
            "it wakes as its support {change}"
        );
        for _ in 0..16 {
            app.update();
        }
        assert!(
            app.world().get::<Position>(resting).unwrap().0.y < 1.1,
            "it falls as its support {change}"
        );
    }

    /// NOTHING SLEEPS IN THE AIR: a stack asleep on a static support, a body that is no piece
    /// under one that is, wakes whole in the tick after the support stops holding it, whichever way
    /// it does, and falls. Each row has one wake behind it (module doc, THE WAKES A SUPPORT OWES):
    /// [`wake_on_static_moved`] for "is reshaped", "is re-layered" and "moves with its root",
    /// `collider_rehome` for "leaves its root", avian's own for the others. Fixture: the support is
    /// the child collider of a static root, its top at 1 m.
    #[test]
    fn what_sleeps_on_a_support_falls_however_the_support_goes() {
        type Change = fn(&mut World, Entity, Entity);
        let changes: [(&str, Change); 10] = [
            ("goes", |world, support, _| {
                world.despawn(support);
            }),
            ("goes with its root", |world, _, root| {
                world.despawn(root);
            }),
            ("is disabled", |world, support, _| {
                world.entity_mut(support).insert(ColliderDisabled);
            }),
            ("turns sensor", |world, support, _| {
                world.entity_mut(support).insert(Sensor);
            }),
            ("is reshaped", |world, support, _| {
                *world.get_mut::<Collider>(support).unwrap() = Collider::cuboid(20.0, 0.2, 20.0);
            }),
            ("is re-layered", |world, support, _| {
                world
                    .entity_mut(support)
                    .insert(CollisionLayers::new([Layer::Terrain], LayerMask::NONE));
            }),
            ("moves with its root", |world, _, root| {
                world.get_mut::<Position>(root).unwrap().0 += Vec3::NEG_Y;
            }),
            ("has its root disabled", |world, _, root| {
                world.entity_mut(root).insert(RigidBodyDisabled);
            }),
            ("has its root turn dynamic", |world, _, root| {
                world.entity_mut(root).insert(RigidBody::Dynamic);
            }),
            (
                "leaves its root for a falling body",
                |world, support, root| {
                    let at = *world.get::<Position>(root).unwrap();
                    let body = world
                        .spawn((Transform::from_translation(at.0), at, RigidBody::Dynamic))
                        .id();
                    world.entity_mut(support).insert(ChildOf(body));
                },
            ),
        ];
        for (change, apply) in changes {
            let mut app = settling(Vec3::NEG_Y * 9.81);
            let at = Vec3::Y * 0.5;
            let root = app
                .world_mut()
                .spawn((
                    Transform::from_translation(at),
                    Position(at),
                    RigidBody::Static,
                ))
                .id();
            let support = app
                .world_mut()
                .spawn((
                    ChildOf(root),
                    Transform::IDENTITY,
                    Collider::cuboid(20.0, 1.0, 20.0),
                    CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
                ))
                .id();
            let lower = other_body(&mut app, Vec3::Y * 1.21);
            let upper = piece(&mut app, Vec3::Y * 1.62);
            until_asleep(&mut app, upper);
            let top = app.world().get::<Position>(upper).unwrap().0.y;
            apply(app.world_mut(), support, root);
            wakes_and_falls(&mut app, lower, change);
            assert!(
                app.world().get::<Position>(upper).unwrap().0.y < top - 0.1,
                "the whole stack falls as its support {change}"
            );
        }
    }

    /// A BODY THAT TRULY DISTURBS A SLEEPING BODY WAKES IT AND MEETS FINITE MASS: a hovering body
    /// sliding into a body asleep on the ground, a tank's stand-in (no piece) or a thrown piece,
    /// finds it awake and moving in the first tick the two touch, and pushes it. No game code runs
    /// here: this is the tripwire on avian's wake-on-touch (`collision/narrow_phase/system_param.rs:
    /// 247-261`, `dynamics/solver/islands/mod.rs:964-966`) that a sleeping piece or launched
    /// turret rests on, and the one test of it.
    #[test]
    fn a_body_that_touches_a_sleeping_body_wakes_and_pushes_it() {
        for mover_is_a_piece in [false, true] {
            let mut app = settling(Vec3::NEG_Y * 9.81);
            slab(&mut app, 0.0);
            let rubble = other_body(&mut app, Vec3::Y * 0.2);
            until_asleep(&mut app, rubble);
            let start = app.world().get::<Position>(rubble).unwrap().0;
            let mut mover = app.world_mut().spawn((
                Position(Vec3::new(-1.5, 0.45, 0.0)),
                Rotation::default(),
                RigidBody::Dynamic,
                GravityScale(0.0),
                Collider::cuboid(0.6, 0.4, 0.6),
                ColliderDensity(1000.0),
                LinearVelocity(Vec3::X * 4.0),
            ));
            if mover_is_a_piece {
                mover.insert((
                    DebrisPiece,
                    CollisionLayers::new([Layer::Debris], LayerMask::ALL),
                ));
            } else {
                mover.insert(CollisionLayers::new([Layer::Vehicle], LayerMask::ALL));
            }
            let mover = mover.id();
            let first_touch = (0..crate::sim_tick::seconds(1)).find(|_| {
                app.update();
                app.world()
                    .resource::<ContactGraph>()
                    .get(mover, rubble)
                    .is_some_and(|(edge, _)| edge.is_touching())
            });
            assert!(first_touch.is_some(), "the mover reached the rubble");
            assert!(
                app.world().get::<Sleeping>(rubble).is_none(),
                "awake at the first touch (mover a piece: {mover_is_a_piece})"
            );
            assert!(
                app.world().get::<LinearVelocity>(rubble).unwrap().0.x > 0.0,
                "the first touch moved it (mover a piece: {mover_is_a_piece})"
            );
            for _ in 0..32 {
                app.update();
            }
            assert!(
                app.world().get::<Position>(rubble).unwrap().0.x - start.x > 0.05,
                "the rubble was pushed (mover a piece: {mover_is_a_piece})"
            );
        }
    }
}
