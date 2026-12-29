//! The game's damage model: the fuze in the march. An `Impact` fuze functions at contact with any
//! solid body, the ground included, and bursts its mode's delay of flight later; the `SpendExit`
//! fuze arms from material-weighted plate chord at a body exit.
use super::march_tests::{flat_grid, spawn_round, world_with_plate};
use super::*;
use crate::rounds::fuze::Trigger;
use crate::substances::SubstanceRegistry;

// Fixture data: a 0.4 m slab centred 4 m down range of the muzzle, the 88 mm fixture round at
// 800 m/s.
const ORIGIN: Vec3 = Vec3::new(0.0, 2.0, 2.0);
const PLATE: Vec3 = Vec3::new(0.0, 2.0, -2.0);
const THICKNESS: f32 = 0.4;
const SPEED: f32 = 800.0;
/// Fixture data: a sensitivity of the shipped high-explosive round's magnitude (N).
const SENSITIVITY_N: f32 = 30.0;
/// Fixture data: the shipped `delay` mode's delay (s).
const DELAY_S: f32 = 0.1;

fn impact(delay: f32) -> burst::Burst {
    let mut inputs = burst::fixture_inputs();
    inputs.trigger = Trigger::Impact {
        sensitivity_n: SENSITIVITY_N,
    };
    inputs.delay = delay;
    burst::Burst::derived(march_tests::FIXTURE_88, burst::FIXTURE_STEEL, &inputs).unwrap()
}

fn shot(app: &mut App, origin: Vec3, velocity: Vec3, burst: burst::Burst) -> Entity {
    app.insert_resource(RetainSpentShells(true));
    let shell = spawn_round(app, march_tests::FIXTURE_88, origin, velocity);
    let mut round = app.world_mut().get_mut::<Projectile>(shell).unwrap();
    round.fuze = burst::Fuze::of(Some(burst));
    // No drag: the fuze's clock is read off the flight without the drag law in it.
    round.flying.drag_k = 0.0;
    shell
}

/// A world with the fixture slab made of the shipped substance `substance`.
fn slab_of(substance: &str) -> App {
    slab(Vec3::new(3.0, 3.0, THICKNESS), PLATE, substance)
}

/// A world with one slab of the shipped substance `substance`, extents `size`, centred at `at`.
fn slab(size: Vec3, at: Vec3, substance: &str) -> App {
    let mut app = world_with_plate(size, at);
    let material = walk::VolumeMaterial::of(SubstanceRegistry::shipped_static(), substance)
        .expect("a shipped hard substance");
    let world = app.world_mut();
    for mut volume in world.query::<&mut BallisticVolume>().iter_mut(world) {
        volume.material = material;
    }
    app
}

/// The face of the shipped `substance` that looks along `normal`.
fn face_of(substance: &str, normal: Vec3) -> BurstFace {
    let hard = SubstanceRegistry::shipped_static().hard(substance);
    let feedback = hard.expect("a shipped hard substance").feedback;
    BurstFace { normal, feedback }
}

fn advance(app: &mut App) {
    for _ in 0..16 {
        app.update();
    }
}

/// The game's damage model: fuze authors specify plate met, independently of the potency
/// share. Reading charged work instead leaves these thin plates unarmed, differently by calibre.
/// Fixture data: two replica-scaled bodies and plates on either side of a 35 reference-mm gate.
#[test]
fn the_same_plate_arms_both_calibres_independently_of_thin_work() {
    for scale in [1.0_f32, 2.0] {
        let body = RoundBody {
            caliber: march_tests::FIXTURE_88.caliber * scale,
            mass: march_tests::FIXTURE_88.mass * scale.powi(3),
            ..march_tests::FIXTURE_88
        };
        for thickness in [0.034, 0.036, 0.05] {
            let mut app = world_with_plate(Vec3::new(3.0, 3.0, thickness), PLATE);
            app.insert_resource(RetainSpentShells(true));
            let mut inputs = burst::fixture_inputs();
            inputs.trigger = Trigger::SpendExit { arming_spend: 35.0 };
            let burst = burst::Burst::derived(body, burst::FIXTURE_STEEL, &inputs).unwrap();
            let shell = spawn_round(&mut app, body, ORIGIN, Vec3::NEG_Z * SPEED);
            app.world_mut().get_mut::<Projectile>(shell).unwrap().fuze =
                burst::Fuze::of(Some(burst));
            advance(&mut app);
            let burst_count = app
                .world()
                .get::<PenetrationMarks>(shell)
                .unwrap()
                .log
                .iter()
                .filter(|mark| matches!(mark, ArmourMark::Burst { .. }))
                .count();
            assert_eq!(
                burst_count,
                usize::from(thickness > 0.035),
                "plate {thickness} m, calibre {} m",
                body.caliber
            );
        }
    }
}

/// The shell's one burst: where, at what speed, and how long it waited at rest.
fn burst_mark(app: &App, shell: Entity) -> (Vec3, f32, f32) {
    let bursts: Vec<_> = app
        .world()
        .get::<PenetrationMarks>(shell)
        .unwrap()
        .log
        .iter()
        .filter_map(|mark| match mark {
            ArmourMark::Burst {
                at, speed, after, ..
            } => Some((*at, *speed, *after)),
            _ => None,
        })
        .collect();
    assert_eq!(bursts.len(), 1, "one burst: {bursts:?}");
    bursts[0]
}

/// The game's damage model: an `Impact` fuze in its instant mode bursts at the struck face, in
/// flight, on a body as weak as the shipped wood, on a house's brick wall and on the shipped armour
/// alike: its resisting force at contact exceeds any sensitivity of newtons. The burst is told
/// there, which is where its flash is drawn. The high-explosive round's instant mode relies on it.
/// A trigger read at the exit, or a force that never reaches the fuze, moves the burst off the face
/// or loses it.
#[test]
fn an_impact_fuze_functions_at_contact_on_wood_and_on_armour() {
    // Fixture data: a wall one brick thick, 0.25 m.
    for (substance, thickness) in [("Wood", THICKNESS), ("Brick", 0.25), ("RHA", THICKNESS)] {
        let mut app = slab(Vec3::new(3.0, 3.0, thickness), PLATE, substance);
        listen(&mut app);
        let burst = impact(0.0);
        let shell = shot(&mut app, ORIGIN, Vec3::NEG_Z * SPEED, burst);
        advance(&mut app);
        let (at, speed, after) = burst_mark(&app, shell);
        assert_eq!(
            app.world().resource::<Heard>().bursts,
            [(at, burst.blast, Some(face_of(substance, Vec3::Z)))],
            "{substance}: told once, where it bursts and on what"
        );
        let face = PLATE.z + 0.5 * thickness;
        assert!(
            (at.z - face).abs() < 1e-4,
            "{substance}: at the face, not {at}"
        );
        assert!(
            speed > 0.99 * SPEED,
            "{substance}: in flight, at {speed} m/s"
        );
        assert_eq!(after, 0.0, "{substance}");
    }
}

/// The game's damage model: a round that a weak body leaves unarmed bursts on the later face that arms
/// it, though both are met in one crossing of one body, and is told that face. What is drawn of a shell
/// that bursts behind a plank relies on it. Mutant: a crossing that forgets which face armed the fuze.
/// Fixture: one body of a plank and, 0.25 m behind it, armour; a sensitivity between their forces, at
/// the factor halfway between theirs by ratio (40 and 1000).
#[test]
fn a_round_bursts_on_the_later_face_that_arms_it() {
    let mut app = slab(Vec3::new(3.0, 3.0, 0.1), PLATE, "Wood");
    let world = app.world_mut();
    let mut volumes = world.query::<(Entity, &BallisticVolume)>();
    let (body, plank) = volumes.single(world).unwrap();
    let mut armour = plank.clone();
    armour.material = walk::VolumeMaterial::of(SubstanceRegistry::shipped_static(), "RHA").unwrap();
    world.spawn((
        ChildOf(body),
        Transform::from_xyz(0.0, 0.0, -0.5),
        Collider::cuboid(3.0, 3.0, THICKNESS),
        CollisionLayers::new([Layer::Armor], LayerMask::ALL),
        armour,
    ));
    march_tests::settle(&mut app);
    listen(&mut app);
    let mut inputs = burst::fixture_inputs();
    let force = bound(march_tests::FIXTURE_88).resisting_force(SPEED, 200.0);
    inputs.trigger = Trigger::Impact {
        sensitivity_n: force as f32,
    };
    let burst =
        burst::Burst::derived(march_tests::FIXTURE_88, burst::FIXTURE_STEEL, &inputs).unwrap();
    let shell = shot(&mut app, ORIGIN, Vec3::NEG_Z * SPEED, burst);
    advance(&mut app);
    let (at, ..) = burst_mark(&app, shell);
    let face = PLATE.z - 0.5 + 0.5 * THICKNESS;
    assert!((at.z - face).abs() < 1e-3, "on the armour's face, not {at}");
    let told = Some(face_of("RHA", Vec3::Z));
    assert_eq!(
        app.world().resource::<Heard>().bursts,
        [(at, burst.blast, told)]
    );
}

/// What a view and the network hear of a round.
#[derive(Resource, Default)]
struct Heard {
    /// Each burst's place, blast energy and the face it met.
    bursts: Vec<(Vec3, f32, Option<BurstFace>)>,
    /// Each strike on the ground: the round's style, how it arrives, and the blast it sets off there, J.
    grounds: Vec<(crate::rounds::ImpactStyle, Vec3, f32)>,
    paths: Vec<FlightOutcome>,
}

fn listen(app: &mut App) {
    app.init_resource::<Heard>()
        .add_observer(|burst: On<ShellBurst>, mut heard: ResMut<Heard>| {
            (heard.bursts).push((burst.position, burst.blast_j, burst.face));
        })
        .add_observer(|impact: On<Impact>, mut heard: ResMut<Heard>| {
            if let ImpactSurface::Terrain { arriving, blast_j } = impact.surface {
                heard.grounds.push((impact.style, arriving, blast_j));
            }
        })
        .add_observer(|path: On<FlightOutcome>, mut heard: ResMut<Heard>| {
            heard.paths.push(path.clone());
        });
}

/// The game's damage model: a round's burst is told once, where it happens, to the authority's own
/// view and to a player's copy that has only the published paths, each arriving alone and in any
/// order. It tells the face the round bursts on or lies in, and none where it bursts past one or on the
/// ground. The nose piece that flies on strikes the ground as its own mass. A strike on the ground tells
/// the way and the speed the round arrives with, and the blast it sets off there, which throw the earth.
/// What is drawn of an explosive round relies on it. Mutants: a path that leaves the burst out; a burst
/// published after the stop it belongs to; a nose piece that keeps the round's style, or its burst; a
/// strike that tells the rest after the stop, or no blast; a face kept from an earlier crossing; a copy
/// that draws an outcome, or retires, before the ones ahead of it have arrived.
/// Fixture: a slab whose upper face lies 2 m over flat ground, struck from above, and the ground
/// beside it.
#[test]
fn a_burst_is_told_once_where_it_happens_and_the_nose_lands_as_itself() {
    const FACE: f32 = 2.0;
    enum Lands {
        Nose,
        Whole,
        Nothing,
    }
    for (case, x, substance, thickness, delay, burst_at, on_slab, lands) in [
        (
            "on the slab's face",
            0.0,
            "Wood",
            0.1,
            0.0,
            FACE..=FACE,
            true,
            Lands::Nose,
        ),
        (
            "past the slab",
            0.0,
            "Wood",
            0.1,
            1.0 / SPEED,
            0.5..=1.5,
            false,
            Lands::Nose,
        ),
        (
            "at rest inside",
            0.0,
            "RHA",
            1.0,
            DELAY_S,
            1.0..=FACE,
            true,
            Lands::Nothing,
        ),
        (
            "on the ground",
            10.0,
            "Wood",
            0.1,
            DELAY_S,
            0.0..=0.0,
            false,
            Lands::Whole,
        ),
    ] {
        let mut app = slab(
            Vec3::new(3.0, thickness, 3.0),
            Vec3::Y * (FACE - 0.5 * thickness),
            substance,
        );
        app.insert_resource(flat_grid(0.0))
            .insert_resource(crate::ShotClock(crate::sim_tick::SimTick::new(100)));
        listen(&mut app);
        let burst = impact(delay);
        let shell = shot(&mut app, Vec3::new(x, 4.0, 0.0), Vec3::NEG_Y * SPEED, burst);
        app.world_mut()
            .entity_mut(shell)
            .insert(Shot(path::tests::shot()));
        let fired = app.world().get::<Projectile>(shell).unwrap().impact_style();
        advance(&mut app);
        let (at, _, _) = burst_mark(&app, shell);
        assert!(
            (burst_at.start() - 1e-4..=burst_at.end() + 1e-4).contains(&at.y),
            "{case}: {at}"
        );
        let told = app.world_mut().remove_resource::<Heard>().unwrap();
        let face = on_slab.then(|| face_of(substance, Vec3::Y));
        assert_eq!(told.bursts, [(at, burst.blast, face)], "{case}");
        let landed: &[_] = match lands {
            Lands::Nose => &[(fired.of_piece(burst.nose.mass), 0.0)],
            Lands::Whole => &[(fired, burst.blast)],
            Lands::Nothing => &[],
        };
        let struck: Vec<_> = (told.grounds.iter())
            .map(|(style, arriving, blast_j)| {
                // It falls straight, a few metres: a whole round has lost none of its speed to see.
                let speed = arriving.dot(Vec3::NEG_Y);
                let least = match lands {
                    Lands::Whole => 0.99 * SPEED,
                    _ => 0.0,
                };
                assert!(speed > least && speed < 1.01 * SPEED, "{case}: {arriving}");
                (*style, *blast_j)
            })
            .collect();
        assert_eq!(struck, landed, "{case}");

        let last_first: Vec<_> = told.paths.iter().rev().cloned().collect();
        for (order, arriving) in [("in order", told.paths), ("last first", last_first)] {
            let (mut copy, entity) = path::tests::replica_app();
            copy.world_mut().get_mut::<Projectile>(entity).unwrap().fuze =
                burst::Fuze::of(Some(burst));
            listen(&mut copy);
            for path in arriving {
                let mut paths = copy.world_mut().resource_mut::<SanctionedShots>();
                assert_eq!(paths.insert(path), SanctionedInsert::Inserted, "{case}");
                copy.update();
            }
            let drawn = copy.world().resource::<Heard>();
            assert_eq!(drawn.bursts, told.bursts, "{case}: a copy, {order}");
            assert_eq!(drawn.grounds, told.grounds, "{case}: a copy, {order}");
            assert!(
                copy.world().get_entity(entity).is_err(),
                "{case}: retired, {order}"
            );
        }
    }
}

/// The game's damage model: the ground functions an `Impact` fuze. It stops the round dead, so the
/// instant mode bursts on its surface and the delay mode waits out its whole delay there. The
/// high-explosive round's ground bursts rely on it; a ground branch that never reached the fuze
/// leaves the round with no burst at all.
#[test]
fn the_ground_functions_an_impact_fuze_in_either_mode() {
    for delay in [0.0, DELAY_S] {
        let mut app = world_with_plate(Vec3::ONE, Vec3::splat(900.0));
        app.insert_resource(flat_grid(0.0));
        let shell = shot(&mut app, Vec3::Y * 2.0, Vec3::NEG_Y * SPEED, impact(delay));
        advance(&mut app);
        let (at, speed, after) = burst_mark(&app, shell);
        assert!(at.y.abs() < 1e-5, "on the surface: {at}");
        assert_eq!(speed, 0.0, "at rest");
        assert!((after - delay).abs() < 1e-6, "waits {after} s of {delay}");
    }
}

/// The game's damage model: an `Impact` fuze's delay is flight time from contact. It keeps its
/// seconds when the round slows, and no exit or bounce after contact restarts it; a force below
/// the sensitivity leaves it unarmed. The high-explosive round's delay mode relies on this to
/// burst `delay_s` past the body it struck. A metres count, which `SpendExit` keeps, bursts late
/// after the slab has slowed the round; a restart at the exit bursts late by the crossing.
#[test]
fn an_impact_delay_is_flight_time_from_contact() {
    let burst = impact(DELAY_S);
    let mut fuze = burst::Fuze::of(Some(burst));
    fuze.entered(f64::from(SENSITIVITY_N.next_down()), SPEED, None, 0.0);
    assert_eq!(fuze, burst::Fuze::Unarmed(burst), "below the sensitivity");
    fuze.entered(f64::from(SENSITIVITY_N), SPEED, None, 0.0);
    fuze.flown(0.2 * DELAY_S * SPEED);
    fuze.exited(1.0e6, 0.5 * SPEED, None);
    fuze.bounced(0.5 * SPEED, None);
    fuze.at_speed(0.5 * SPEED);
    let left = fuze.delay_left().unwrap();
    assert!((left - 0.8 * DELAY_S).abs() < 1e-6, "{left} s left");
    let before = fuze;
    fuze.entered(f64::INFINITY, SPEED, None, 0.0);
    assert_eq!(fuze, before, "an armed fuze functions once");

    let mut app = slab_of("Wood");
    let shell = shot(&mut app, ORIGIN, Vec3::NEG_Z * SPEED, burst);
    advance(&mut app);
    let (at, speed, after) = burst_mark(&app, shell);
    assert!(
        speed < 0.99 * SPEED,
        "fixture: the slab slows the round ({speed} m/s)"
    );
    assert_eq!(after, 0.0, "in flight");
    // The crossing at no less than its exit speed, then the free flight at the burst's speed.
    let exit = PLATE.z - 0.5 * THICKNESS;
    let flight_s = THICKNESS / SPEED + (exit - at.z) / speed;
    assert!(
        (flight_s - DELAY_S).abs() < 1e-3,
        "{flight_s} s of flight from contact to the burst at {at}, {speed} m/s"
    );
}

/// The game's damage model: a round whose fuze runs is kept past everything solid and bursts there,
/// since the burst's fields reach back. Mutant: a flight ended by the bounds alone loses its burst.
/// Fixture: ground to 4 m from the centre, and the slab inside it.
#[test]
fn a_running_fuze_bursts_beyond_everything_solid() {
    let mut app = slab_of("Wood");
    app.insert_resource(crate::map::tests::fixture_manifest(4.0, -1024.0, 2048.0));
    listen(&mut app);
    let shell = shot(&mut app, ORIGIN, Vec3::NEG_Z * SPEED, impact(DELAY_S));
    advance(&mut app);
    let bursts = &app.world().resource::<Heard>().bursts;
    assert!(
        matches!(bursts[..], [(at, _, None)] if at.z < -4.0),
        "{bursts:?}"
    );
    assert!(app.world().get_entity(shell).is_err(), "its nose is let go");
}

/// The game's damage model: the exact free-flight apex is a transient state, never a skipped
/// step that repeats the old upward velocity forever. An armed count spends the stationary
/// tick too. FIXTURE DATA: the upward velocity cancelled by one manual gravity step.
#[test]
fn an_exact_apex_advances_the_clock_and_falls_on_the_next_step() {
    for armed in [false, true] {
        let mut app = world_with_plate(Vec3::ONE, Vec3::splat(-500.0));
        let dt = app.world().resource::<Time>().delta_secs();
        let origin = Vec3::Y * 10.0;
        let shell = shot(&mut app, origin, -gravity() * dt, impact(0.1));
        let mut round = app.world_mut().get_mut::<Projectile>(shell).unwrap();
        if armed {
            round
                .fuze
                .entered(f64::from(SENSITIVITY_N), 1000.0, None, 0.0);
        } else {
            round.fuze = burst::Fuze::Inert;
        }
        app.update();
        let round = app
            .world()
            .get::<Projectile>(shell)
            .expect("the apex round survives");
        assert_eq!(round.velocity, Vec3::ZERO);
        assert_eq!(
            app.world().get::<Transform>(shell).unwrap().translation,
            origin
        );
        if armed {
            assert!((round.fuze.delay_left().unwrap() - (0.1 - dt)).abs() < 1.0e-6);
        }
        app.update();
        assert!(app.world().get::<Projectile>(shell).unwrap().velocity.y < 0.0);
        assert!(app.world().get::<Transform>(shell).unwrap().translation.y < origin.y);
    }
}

/// The game's damage model: an armed delay that expires during the zero-displacement step
/// bursts at rest at its actual remaining wait. FIXTURE DATA: a delay shorter than one tick.
#[test]
fn a_delay_expiring_at_the_apex_bursts_without_freezing() {
    let mut app = world_with_plate(Vec3::ONE, Vec3::splat(-500.0));
    let dt = app.world().resource::<Time>().delta_secs();
    let origin = Vec3::Y * 10.0;
    let delay = dt * 0.5;
    let shell = shot(&mut app, origin, -gravity() * dt, impact(delay));
    app.world_mut()
        .get_mut::<Projectile>(shell)
        .unwrap()
        .fuze
        .entered(f64::from(SENSITIVITY_N), 1000.0, None, 0.0);
    app.update();
    assert!(app.world().get::<Projectile>(shell).is_none());
    let (at, speed, after) = burst_mark(&app, shell);
    assert_eq!(at, origin);
    assert_eq!(speed, 0.0);
    assert!((after - delay).abs() < 1.0e-6);
}

/// The game's damage model: invalid internal velocity must fail in every build, never leave a
/// round silently stuck. The fixture mutates a valid spawned round to a non-finite state.
#[test]
#[should_panic(expected = "carries finite flight velocity")]
fn nonfinite_flight_velocity_is_an_invariant_failure() {
    let mut app = world_with_plate(Vec3::ONE, Vec3::splat(-500.0));
    let shell = shot(&mut app, ORIGIN, Vec3::NEG_Z * SPEED, impact(DELAY_S));
    app.world_mut()
        .get_mut::<Projectile>(shell)
        .unwrap()
        .velocity
        .x = f32::NAN;
    app.update();
}

/// Fixture data: a tank behind the fixture wall, its body 6 m down range of the muzzle, its armour
/// a front and a rear plate 3 m apart and a floor and a roof, so its box spans 4.49 m to 7.51 m
/// down range. Returns its body.
fn tank_behind_the_wall(app: &mut App) -> Entity {
    use avian3d::prelude::{Collider, CollisionLayers, LayerMask, RigidBody};
    let body = app
        .world_mut()
        .spawn((Transform::from_xyz(0.0, ORIGIN.y, -6.0), RigidBody::Static))
        .id();
    let plate = Vec3::new(3.0, 2.0, 0.02);
    let deck = Vec3::new(3.0, 0.1, 3.0);
    for (size, at) in [
        (plate, Vec3::Z * 1.5),
        (plate, Vec3::NEG_Z * 1.5),
        (deck, Vec3::NEG_Y),
        (deck, Vec3::Y),
    ] {
        app.world_mut().spawn((
            Transform::from_translation(at),
            ChildOf(body),
            Collider::cuboid(size.x, size.y, size.z),
            CollisionLayers::new([crate::Layer::Armor], LayerMask::ALL),
            BallisticVolume {
                material: walk::VolumeMaterial::fixture(1000.0),
                substance: "RHA".to_string(),
            },
            crate::damage::VolumeOf(body),
        ));
    }
    crate::ballistics::armour_set::fixture(app.world_mut(), body);
    for _ in 0..8 {
        app.update();
    }
    body
}

/// The game's damage model: a burst is contained by the box of the tank the round is in, whatever
/// armed its fuze. An `Impact` fuze functions on a wall, which has no tank, and its delay carries
/// the round through the tank's front plate: it bursts inside the tank's box, and its burst names
/// that tank (`ArmourMark::Burst::inside`), so its field ends at the box and it casts no blast
/// (`construction::breakage::read_shell`). A shorter delay bursts between the wall and the tank,
/// in the open. A containment read from the fuze's attribution, which is the wall's (none), fails
/// it. Fixture: a 2 cm wall and [`tank_behind_the_wall`]; delays of 4 m and 1.6 m of flight.
#[test]
fn a_burst_inside_a_tank_box_is_contained_whatever_armed_its_fuze() {
    for (metres, contained) in [(4.0, true), (1.6, false)] {
        let mut app = world_with_plate(Vec3::new(3.0, 3.0, 0.02), PLATE);
        let tank = tank_behind_the_wall(&mut app);
        let shell = shot(
            &mut app,
            ORIGIN,
            Vec3::NEG_Z * SPEED,
            impact(metres / SPEED),
        );
        advance(&mut app);
        let bursts: Vec<_> = app
            .world()
            .get::<PenetrationMarks>(shell)
            .unwrap()
            .log
            .iter()
            .filter_map(|mark| match mark {
                ArmourMark::Burst {
                    at, tank, inside, ..
                } => Some((*at, *tank, *inside)),
                _ => None,
            })
            .collect();
        let [(at, armed_by, inside)] = bursts[..] else {
            panic!("one burst: {bursts:?}");
        };
        assert_eq!(armed_by, None, "fixture: the wall armed the fuze");
        assert_eq!(
            inside,
            contained.then_some(tank),
            "a burst at {at} after {metres} m of delay"
        );
    }
}
