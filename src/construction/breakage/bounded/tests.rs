//! The contact law wired into the step, on a generic wall fixture (game state only).

use avian3d::collision::contact_types::ContactId;
use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;

use super::super::tests::{composed_kind, seamed};
use super::*;
use crate::avian_ext::contact_reduction::ReducibleContacts;
use crate::construction::fracture::bound::Price;
use crate::construction::tests::{STRONG_MORTAR, wall_construction};

/// Invariant: a body lying against a wall, whose every contact has its own normal by a little, is
/// priced along few directions, and every contact still presses along one of them. [`bound`] pays a
/// plug and a boundary sum a push, and a contact no push leans with would be bounded by nothing.
/// Mutants: every normal that differs is its own push; a normal near a push is dropped without one.
/// Fixture: a hundred normals within 3 degrees of one face, a second face a right angle off, and a
/// body that lies still under a force along neither.
#[test]
fn a_body_lying_against_a_wall_is_priced_along_few_directions_and_each_contact_along_one() {
    let touch = |into: DVec3| Touch {
        point: At {
            contact: ContactId::PLACEHOLDER,
            manifold: 0,
            point: 0,
        },
        cell: 0,
        at: Vec3::ZERO,
        into: into.normalize(),
    };
    let off = |k: usize| (k as f64 * 0.7).sin() * 2.0_f64.to_radians().tan();
    let mut touches: Vec<Touch> = (0..100)
        .map(|k| touch(DVec3::new(off(k), off(k + 31), 1.0)))
        .collect();
    touches.push(touch(DVec3::X));
    let pushes = pushes(DVec3::ZERO, DVec3::NEG_Y, &touches);
    assert_eq!(pushes.len(), 3, "the force and the two faces: {pushes:?}");
    for touch in &touches {
        assert!(
            (pushes.iter()).any(|push| push.along.dot(touch.into) > SAME_WAY && push.lean > 0.0),
            "{:?} presses along none of {pushes:?}",
            touch.into
        );
    }
}

/// Invariant: each owner's result comes back in the owners' order, whichever worker took it and
/// however many there are. [`bound_contacts`], [`BeltYield`] and [`release`] hand bounds,
/// forces and freed cells on in that order. This witnesses the order alone; that a task touches
/// no other owner's state is by construction ([`per_owner`]). Mutant: results gathered as
/// workers finish, or split by worker and not rejoined in order. Fixture: nine owners, one more
/// than the widest pool, each task yielding so that later ones can finish first.
#[test]
fn owners_come_back_in_their_order_on_any_pool() {
    let owners: Vec<usize> = (0..9).collect();
    for threads in [1, 2, 8] {
        let pool = bevy::tasks::TaskPoolBuilder::new()
            .num_threads(threads)
            .build();
        let done = per_owner(&pool, &mut owners.clone(), |&mut owner| {
            if owner % 2 == 0 {
                std::thread::yield_now();
            }
            owner
        });
        assert_eq!(done, owners, "{threads} threads");
    }
}

/// Fixture: a brick leaf 6 m long, 2.4 m high and 0.25 m thick in 1 m by 0.6 m cells, and a
/// rigid box 2 m wide, 1.2 m high and 2 m long sent at its middle along +z from 0.175 m short.
const WALL: Vec3 = Vec3::new(6.0, 2.4, 0.25);
const BOX: Vec3 = Vec3::new(2.0, 1.2, 2.0);
const START: Vec3 = Vec3::new(0.0, 1.0, -1.3);

/// The fixture wall with a box of `mass` kg at `at`, moving at `speed` m/s along +z.
fn wall_and_box(mass: f32, at: Vec3, speed: f32) -> (App, Entity, Entity) {
    let kind = wall_construction(WALL, [6, 4, 1], "Brick", schema::SurfaceFrame::Upright);
    let (mut app, root) = composed_kind(false, &kind);
    for _ in 0..3 {
        app.update();
    }
    let body = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Position(at),
            Rotation::default(),
            Collider::cuboid(BOX.x, BOX.y, BOX.z),
            Mass(mass),
            NoAutoMass,
            piece_layers(),
            LinearVelocity(Vec3::Z * speed),
            SleepingDisabled,
        ))
        .id();
    (app, root, body)
}

/// Fixture: a bound on the points a box lays on the leaf, which [`rounding`] asserts
/// (MEASURED: 4 on the steps read; #412).
const POINTS: usize = 16;

fn substeps(app: &App) -> f64 {
    f64::from(app.world().resource::<SubstepCount>().0)
}

/// The f32 rounding of a body's speed over a step, as a fraction of the speed: the solve moves
/// it once for each point in each of a substep's two passes, each move rounding to half an ulp.
/// An energy read from the speed carries twice it.
fn rounding(app: &App, root: Entity) -> f64 {
    let mut laid = BTreeMap::<Entity, usize>::new();
    for pair in app.world().resource::<ContactGraph>().iter_active() {
        let body = match (pair.body1, pair.body2) {
            (Some(one), Some(other)) if one == root => other,
            (Some(one), Some(other)) if other == root => one,
            _ => continue,
        };
        let points = pair.manifolds.iter().map(|manifold| manifold.points.len());
        *laid.entry(body).or_default() += points.sum::<usize>();
    }
    assert!(
        laid.values().all(|&points| points <= POINTS),
        "fixture: a box lays at most {POINTS} points on the leaf: {laid:?}"
    );
    f64::from(f32::EPSILON) * POINTS as f64 * substeps(app)
}

/// The fixed step, s.
fn step(app: &App) -> f64 {
    let step = app.world().resource::<Time<Fixed>>().timestep();
    f64::from(step.as_secs_f32())
}

/// The kinetic energy of translation a body of `mass` kg has lost since it moved at `speed`
/// m/s, J.
fn lost(app: &App, body: Entity, mass: f32, speed: f32) -> f64 {
    let now = app.world().get::<LinearVelocity>(body).unwrap().0;
    0.5 * f64::from(mass) * (f64::from(speed).powi(2) - now.as_dvec3().length_squared())
}

/// The work `root`'s cells have taken, J, per chunk.
fn work(app: &App, root: Entity) -> Vec<f64> {
    app.world().get::<Breakage>(root).unwrap().live.work.clone()
}

/// The box of `mass` kg sent at `speed` m/s, after 2.5 s: where its centre is along z (m), its
/// speed along z (m/s) and the cells the wall lost.
fn sent(mass: f32, speed: f32) -> (f32, f32, usize) {
    let (mut app, _, body) = wall_and_box(mass, START, speed);
    let mut freed = 0;
    for _ in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(2500)) {
        app.update();
        freed += app.world().resource::<BoundAccount>().freed.len();
    }
    (
        app.world().get::<Position>(body).unwrap().0.z,
        app.world().get::<LinearVelocity>(body).unwrap().0.z,
        freed,
    )
}

/// Invariant: the law reaches the solver and the release. A body whose momentum the leaf's bonds
/// cannot take crosses it still moving, and the cells in its way leave; a body they can stop
/// does not pass the same leaf. Every body that meets standing matter relies on it. Mutants: no
/// bound handed to the solver (the heavy box stops dead on a rigid wall), a block bounded at
/// nothing or freed by any touch (the light box passes).
#[test]
fn a_leaf_gives_to_a_body_its_bonds_cannot_stop_and_stops_one_they_can() {
    // Fixture: 57 t and 20 kg, each at 4.5 m/s.
    let (reached, speed, freed) = sent(57_000.0, 4.5);
    assert!(
        reached - BOX.z / 2.0 > WALL.z && speed > 0.0 && freed > 0,
        "the heavy box crosses: at {reached} m, {speed} m/s, {freed} cells freed"
    );
    let (reached, ..) = sent(20.0, 4.5);
    assert!(
        reached + BOX.z / 2.0 < WALL.z,
        "the light box does not pass: at {reached} m"
    );
}

/// Invariant: a cell's bonds never give work back, they take no more than the body lost, and
/// a block parts on the step its counted work reaches a way's, and on no other. Without the
/// count kept from step to step a slowed body stands inside cells that never leave; every
/// body meeting standing matter relies on it. Premise of the bound on the work: no gravity,
/// nothing else touching the box, and a box that meets the leaf squarely, so it does not turn
/// and no substep's work is negative while it advances; then what its kinetic energy fell by
/// is the most its contacts did on anything, friction's share included. Mutants: the work
/// counted once per give that holds a point, or at the price in place of what was returned
/// (it passes the body's loss); the count cleared on a step that frees nothing (a cell's work
/// falls); a block kept past its work; a block freed by a touch (cells leave on a step whose
/// rows show no way's work reached). Fixture: 57 t at 4.5 m/s and at 0.5 m/s, the energy read
/// until the first cells leave and become bodies of their own.
#[test]
fn bonds_take_the_work_done_on_them_once_and_part_only_when_a_way_is_spent() {
    for speed in [4.5_f32, 0.5] {
        let mass = 57_000.0_f32;
        let (mut app, root, body) = wall_and_box(mass, START, speed);
        let entry = 0.5 * f64::from(mass) * f64::from(speed).powi(2);
        let mut before = work(&app, root);
        let mut parted = false;
        for tick in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(2500)) {
            app.update();
            let now = work(&app, root);
            assert!(
                before.iter().zip(&now).all(|(before, now)| now >= before),
                "tick {tick}: a cell's work fell"
            );
            let account = app.world().resource::<BoundAccount>();
            let reached = (account.blocks.iter()).any(|block| block.taken >= block.price[1]);
            assert!(
                !reached || !account.freed.is_empty(),
                "tick {tick}: a block stands past its work: {:?}",
                account.blocks
            );
            assert!(
                account.freed.is_empty() || reached,
                "tick {tick}: cells leave with no way spent: {:?}",
                account.blocks
            );
            if !parted {
                let (taken, lost) = (now.iter().sum::<f64>(), lost(&app, body, mass, speed));
                assert!(
                    // The loss is a difference of two f32 speeds squared: each is off by half an
                    // ulp at most, so the difference by four ulps of the entry energy.
                    taken <= lost + 4.0 * f64::from(f32::EPSILON) * entry,
                    "tick {tick} at {speed} m/s: the cells took {taken} J of the {lost} J the \
                     box lost"
                );
            }
            parted |= !account.freed.is_empty();
            before = now;
        }
        assert!(parted, "at {speed} m/s the box frees cells");
    }
}

/// Fixture: the two cells squarely in the box's path, (2, 1) and (3, 1) of the wall's 1 m by
/// 0.6 m cells.
const AHEAD: [usize; 2] = [2 + 6, 3 + 6];

/// Invariant: a cell does not stand while a body it cannot stop is deeper in it than its give
/// and the travel of the steps that find and cross it. A hull driving through a wall relies on
/// it not to sink into standing matter. Mutant: a block returning nothing while it stands (its
/// work never counted, or counted and never reached). Fixture: 57 t at 1.5 m/s, 64 kJ, several
/// times the work of any block in its path; two steps of travel, one for the narrow phase to
/// hand the contact over and one to cross.
#[test]
fn a_cell_does_not_stand_in_a_body_past_its_give() {
    let speed = 1.5_f32;
    let (mut app, root, body) = wall_and_box(57_000.0, START, speed);
    let dt = step(&app);
    let mut give = 0.0_f64;
    for tick in 0..crate::sim_tick::ticks(std::time::Duration::from_millis(2500)) {
        app.update();
        let world = app.world();
        give = (world.resource::<BoundAccount>().blocks.iter())
            .map(|block| block.price[1] / block.price[0])
            .fold(give, f64::max);
        let state = &world.get::<Breakage>(root).unwrap().live.state;
        if AHEAD.iter().any(|&c| state.standing(c)) {
            let inside = world.get::<Position>(body).unwrap().0.z + BOX.z / 2.0 + WALL.z / 2.0;
            assert!(
                f64::from(inside) <= give + 2.0 * f64::from(speed) * dt,
                "tick {tick}: the box is {inside} m inside cells that stand, their give {give} m"
            );
        }
    }
    let state = &app.world().get::<Breakage>(root).unwrap().live.state;
    assert!(
        AHEAD.iter().all(|&c| !state.standing(c)),
        "the box frees the cells in its path"
    );
}

/// Invariant: the work a block's cells take over a step is the kinetic energy its points took
/// from the body: `avian_ext::reaction_bound` counts, each substep, the points' impulses times
/// the mean of the speeds they close at before the substep's forces and after its last solve,
/// and `J (v0 + v1) / 2` with `J = m (v0 - v1)` is `m (v0² - v1²) / 2`, however the solve
/// spread the impulse. Loose pieces rely on it: one stopped inside a step is charged half its
/// entry speed times the impulse, and one thrown is not charged at the speed it left with.
/// Mutants: the speed read at the substep's end alone (a body stopped in one substep does no
/// work), or at its start alone (twice the loss). Fixture: 20 kg at 4.5 m/s, which the leaf
/// stops; no gravity, no friction and no turning, so the cells' normal impulses are all that
/// moves the box, and each step's work is the energy the step took while the box advances and
/// none while it backs out.
#[test]
fn cells_take_the_kinetic_energy_of_a_body_they_stop() {
    let (mass, speed) = (20.0_f32, 4.5_f32);
    let (mut app, root, body) = wall_and_box(mass, START, speed);
    (app.world_mut().entity_mut(body)).insert((
        LockedAxes::ROTATION_LOCKED,
        Friction::ZERO.with_combine_rule(CoefficientCombine::Min),
    ));
    let entry = 0.5 * f64::from(mass) * f64::from(speed).powi(2);
    let velocity = |app: &App| {
        app.world()
            .get::<LinearVelocity>(body)
            .unwrap()
            .0
            .as_dvec3()
    };
    let (mut before, mut taken) = (velocity(&app), 0.0);
    for tick in 0..crate::sim_tick::seconds(1) {
        app.update();
        let (after, now) = (velocity(&app), work(&app, root).iter().sum::<f64>());
        let advancing = (before + after).z > 0.0;
        let took = 0.5 * f64::from(mass) * (before.length_squared() - after.length_squared());
        let due = if advancing { took } else { 0.0 };
        assert!(
            (now - taken - due).abs() <= 2.0 * rounding(&app, root) * entry,
            "tick {tick}: the cells took {} J on a step that took {due} J from the box",
            now - taken
        );
        (before, taken) = (after, now);
    }
    assert!(
        before.z < 0.01 * f64::from(speed) && taken > 0.5 * entry,
        "the box is stopped: now at {before} m/s, the cells took {taken} J of {entry} J"
    );
}

/// Invariant: work is force through an advance, so a body that does not advance does none: one
/// pushed back out of the cells it overlaps, one held against them by a force they bear, and one
/// resting on them under gravity. Rubble born beside standing matter and rubble resting on it
/// rely on this not to wear a building away. Mutants: the sign of the advance dropped (the body
/// pushed out does work); the work counted from the impulse alone, or the entering speed read
/// after the step's forces are added to it (the held and the resting body are charged every
/// step the force's impulse times half the speed it adds, `m a dt · a dt / 2`). Fixture: a 1 t
/// box 50 mm inside the leaf's face and at rest; the same box touching the face under 5 kN, and
/// under a gravity turned along +z, which makes the face its floor, each read over 6 s after
/// 1 s to settle. The pushed-out box turns no way, so none of its points advances: Avian's
/// overlap recovery leaves a free box spinning, and where a corner's spin outruns the push-out,
/// which follows the contact frequency Avian caps at half the step's rate, that corner closes on
/// the face and does the work the law counts.
#[test]
fn a_body_pushed_out_held_or_resting_does_no_work() {
    let face = -WALL.z / 2.0 - BOX.z / 2.0;
    let mass = 1000.0_f32;
    let (mut app, root, body) = wall_and_box(mass, Vec3::new(0.0, 1.0, face + 0.05), 0.0);
    (app.world_mut().entity_mut(body)).insert(LockedAxes::ROTATION_LOCKED);
    for _ in 0..crate::sim_tick::seconds(1) {
        app.update();
        assert!(app.world().resource::<BoundAccount>().freed.is_empty());
    }
    assert_eq!(work(&app, root).iter().sum::<f64>(), 0.0);

    // Fixture: the acceleration that holds the box on the face, m/s², and whether it is a loose
    // piece, whose contacts Avian keeps while it lies still (`avian_ext::narrow_phase`).
    for (gravity, held, loose) in [
        (false, 5.0_f32, false),
        (true, 9.81, false),
        (false, 5.0, true),
        (true, 9.81, true),
    ] {
        let (mut app, root, body) = wall_and_box(mass, Vec3::new(0.0, 1.0, face + 0.001), 0.0);
        if loose {
            (app.world_mut().entity_mut(body)).insert(ReducibleContacts);
        }
        if gravity {
            app.insert_resource(Gravity(Vec3::Z * held));
        } else {
            (app.world_mut().entity_mut(body)).insert(ConstantForce(Vec3::Z * held * mass));
        }
        for _ in 0..crate::sim_tick::seconds(1) {
            app.update();
        }
        let settled = work(&app, root).iter().sum::<f64>();
        let steps = crate::sim_tick::seconds(6);
        for _ in 0..steps {
            app.update();
        }
        let grown = work(&app, root).iter().sum::<f64>() - settled;
        // A point found this step lies as deep as it was found.
        let kept = (app.world().resource::<ContactGraph>().iter_active())
            .flat_map(|pair| pair.manifolds.iter().flat_map(|manifold| &manifold.points))
            .any(|point| point.penetration != point.base_penetration);
        assert_eq!(kept, loose, "fixture: a loose piece's contacts are kept");
        let added = f64::from(held) * step(&app);
        let mutant = f64::from(steps) * f64::from(mass) * added * added / 2.0;
        assert!(
            // A substep's force adds `a dt / n` to the speed and the points take it back: a
            // substep ends within a substep's rounding of that speed of rest, and its points,
            // which return the force's impulse `m a dt / n`, do at most that impulse times
            // the residual speed. Over a step's `n` substeps that is the step's rounding over
            // `n²` of `m (a dt)²`, twice the mutant's charge.
            grown <= 2.0 * rounding(&app, root) / substeps(&app).powi(2) * mutant,
            "held at {held} m/s² over 6 s the cells took {grown} J; the mutant charges {mutant} J"
        );
    }
}

/// Invariant: each body on a block may do the work the block had left at the step's start, so
/// two bodies that part it in one step do at most twice that between them, and one body no
/// more than it. The work left is read once, before the step, and a budget is one body's
/// (`avian_ext::reaction_bound`): the second body's share is a residual the design narrative
/// owns, and it is bounded by the bodies on the block, never by their points. Mutants: a
/// budget for each point or each way (the block takes more than the bodies on it times its
/// work); the block's work left shared by nothing at all (it takes whatever stops the
/// bodies). Fixture: boxes 0.4 m wide abreast inside one column of the leaf's 1 m cells, 57 t
/// at 4.5 m/s apiece, far more than the column's bonds take, read on the step the first cells
/// leave; two blocks are equal when their prices are.
#[test]
fn bodies_parting_a_block_together_do_its_work_once_each_at_most() {
    for bodies in [1_usize, 2] {
        let (mut app, root, first) = wall_and_box(57_000.0, START, 4.5);
        app.world_mut().despawn(first);
        for n in 0..bodies {
            app.world_mut().spawn((
                RigidBody::Dynamic,
                Position(START.with_x(0.3 + 0.4 * n as f32)),
                Rotation::default(),
                Collider::cuboid(0.4, BOX.y, BOX.z),
                Mass(57_000.0),
                NoAutoMass,
                piece_layers(),
                LinearVelocity(Vec3::Z * 4.5),
                SleepingDisabled,
            ));
        }
        let rows = (0..32)
            .find_map(|_| {
                app.update();
                let account = app.world().resource::<BoundAccount>();
                (!account.freed.is_empty()).then(|| account.blocks.clone())
            })
            .expect("the boxes free cells");
        let parted: Vec<&BlockRow> = (rows.iter())
            .filter(|row| row.taken >= row.price[1])
            .collect();
        assert!(
            !parted.is_empty(),
            "fixture: the boxes part blocks: {rows:?}"
        );
        let rounding = 2.0 * rounding(&app, root) * 0.5 * 57_000.0 * 4.5 * 4.5;
        for row in parted {
            let on = (rows.iter().filter(|other| other.price == row.price)).count();
            assert_eq!(on, bodies, "fixture: every box is on every block: {rows:?}");
            // The first step on the block: all its work was left, and nothing but the block
            // touches a box, so the work the cut leaves a point is the work it does.
            let work = row.price[1];
            assert!(
                row.taken < on as f64 * (work + rounding),
                "{on} on a block of {work} J did {} J",
                row.taken
            );
        }
    }
}

/// Invariant: a block whose work is reached leaves by the way that takes least work, whichever
/// of its ways holds least and in whatever order its pushes found them, and the cells that
/// leave are that way's. The cut that follows frees exactly those cells, so a block that left
/// by another way would free a plug where a face sheds, or the reverse. The ways are the
/// intact leaf's own (`Standing`), not the law's report of them. Mutants: the way that holds
/// least force, or the first give, parts the block. Fixture: one cell of the leaf, the work
/// its two ways take counted on it up to the lesser.
#[test]
fn a_block_leaves_by_the_way_that_takes_least_work() {
    let (mut app, force, ways, _) = wall_and_belt(1.0);
    let [(through, plug), (shed, sheds)] = ways;
    assert!(
        (through.work < shed.work) != (through.force < shed.force) && plug != sheds,
        "fixture: the way that holds least takes more work, and the two free different cells: \
         {through:?} {plug:?}, {shed:?} {sheds:?}"
    );
    let push = Push {
        along: DVec3::Z,
        closing: 1.0,
        lean: 1.0,
    };
    let gives = [
        Yield {
            way: Way::ShearOut,
            push,
            price: through,
            leaves: plug,
        },
        Yield {
            way: Way::Shed,
            push,
            price: shed,
            leaves: sheds,
        },
    ];
    let least = (gives.iter())
        .min_by(|a, b| a.price.work.total_cmp(&b.price.work))
        .unwrap()
        .clone();
    let chunks = work(&app, force.structure).len();
    for order in [[0, 1], [1, 0]] {
        let gives = gives.clone();
        let least = least.clone();
        let body = force.body;
        let left = (app.world_mut()).run_system_once(
            move |movers: Query<(&LinearVelocity, &AngularVelocity)>| {
                let mut bounds = Bounds::default();
                let press = Press {
                    blocks: vec![Block {
                        body,
                        cells: vec![PRESSED],
                        gives: (order.iter())
                            .map(|&n| (gives[n].clone(), bounds.group(Vec::new(), 0.0)))
                            .collect(),
                    }],
                    ..default()
                };
                let mut work = vec![0.0; chunks];
                work[PRESSED] = 0.5 * least.price.work;
                let (_, standing) = settle(&mut work, &press, &bounds, &movers);
                work[PRESSED] = least.price.work;
                let (rows, leaving) = settle(&mut work, &press, &bounds, &movers);
                (standing, rows[0].way, leaving)
            },
        );
        let (standing, way, leaving) = left.unwrap();
        assert!(
            standing.is_empty(),
            "order {order:?}: {standing:?} leave at half the work"
        );
        assert!(
            way == least.way && leaving.iter().copied().eq(least.leaves.iter().copied()),
            "order {order:?}: {leaving:?} leave by {way:?}; the least work is {:?}'s, {:?}",
            least.way,
            least.leaves
        );
    }
}

/// Fixture: a belt's ask of one cell of standing matter, every step while set.
#[derive(Resource)]
struct Asking(Option<Pressing>);

#[derive(Clone, Copy)]
struct Pressing {
    structure: Entity,
    collider: Entity,
    body: Entity,
    point: Vec3,
    /// Asked of the cell, N.
    force: Vec3,
}

/// Asks inside the step, where the belts' pass does (`track::contact`, Settle): the whole
/// reaction on the body, standing matter asked once, and back the share it does not return.
fn press(
    asking: Res<Asking>,
    mut bodies: Query<(Forces, &ComputedCenterOfMass)>,
    mut matter: BeltYield,
) {
    if let Some(pressing) = asking.0 {
        let (mut forces, centre) = bodies.get_mut(pressing.body).unwrap();
        let ask = Ask {
            structure: pressing.structure,
            collider: pressing.collider,
            body: pressing.body,
            motion: HullMotion::of(&forces, centre.0),
            point: pressing.point,
            force: pressing.force,
        };
        let [kept] = matter.yield_to(&[ask])[..] else {
            panic!("standing matter answers every ask once")
        };
        forces.apply_force_at_point(-ask.force, ask.point);
        ask.give_back(kept, &mut forces);
    }
}

/// Fixture: the cell (3, 2, 0) of the wall's 1 m by 0.6 m cells, which a belt presses at the
/// centre of its near face.
const PRESSED: usize = 3 + 6 * 2;

/// What a way of giving holds, and the cells that leave by it.
type Parting = (Price, Vec<usize>);

/// The fixture wall laid in [`STRONG_MORTAR`], where a push through the leaf holds least by one way
/// and takes least work by another, with [`press`] mounted, a body of `mass` kg without a collider
/// 5 m before the middle of the face of one cell, and what that cell holds against a push through
/// the leaf, with the cells that leave: through its far face, and shed sideways. Returns the app, a
/// force of nothing on the cell for the caller to size, the two ways and the step.
fn wall_and_belt(mass: f32) -> (App, Pressing, [Parting; 2], f64) {
    let wall = wall_construction(WALL, [6, 4, 1], "Brick", schema::SurfaceFrame::Upright);
    let kind = seamed(&wall, STRONG_MORTAR);
    let (mut app, root) = composed_kind(false, &kind);
    crate::track::contact::configure_instants(&mut app);
    app.insert_resource(Asking(None)).add_systems(
        PhysicsSchedule,
        press.in_set(crate::track::contact::BeltStep),
    );
    for _ in 0..3 {
        app.update();
    }
    let (pressed, point) = (PRESSED, Vec3::new(0.5, 1.5, -WALL.z / 2.0));
    let dt = step(&app);
    let mut intact = Breakage::new(kind, 0);
    let standing = standing(&mut intact);
    let scratch = &mut Scratch::default();
    let through = (standing.shear_out(&[pressed], DVec3::Z, scratch))
        .map(|price| (price, scratch.leaves(Way::ShearOut).to_vec()))
        .expect("a single leaf gives through its far face");
    let shed = (standing.shed(&[pressed], DVec3::Z, scratch))
        .map(|price| (price, scratch.leaves(Way::Shed).to_vec()))
        .expect("a leaf sheds a cell");
    let world = app.world_mut();
    let collider = (world.query_filtered::<(Entity, &ColliderOf), With<Element>>())
        .iter(world)
        .find_map(|(collider, of)| (of.body == root).then_some(collider))
        .unwrap();
    let body = world
        .spawn((
            RigidBody::Dynamic,
            // In line with the force, which then turns nothing.
            Position(point - Vec3::Z * 5.0),
            Rotation::default(),
            Mass(mass),
            NoAutoMass,
            SleepingDisabled,
        ))
        .id();
    let force = Pressing {
        structure: root,
        collider,
        body,
        point,
        force: Vec3::ZERO,
    };
    (app, force, [through, shed], dt)
}

/// Invariant: a belt takes from standing matter no more than its bonds return, and a belt that
/// does not advance into the cells frees none. The belts' pass (`track::contact`) sets a belt's
/// whole force on fixed construction and relies on this to cap it. Mutants: [`BeltYield`]
/// returning every force whole (the body keeps the whole force), the force taken back with its
/// sign flipped (the body gains more than the force), cells freed by an over-push alone (they
/// leave under a belt the push drives away). Fixture: a 1 t body clear of the wall and at rest,
/// pushed off the cell's face for one tick with four times the least force it holds.
#[test]
fn a_belt_keeps_what_standing_matter_returns() {
    let mass = 1000.0;
    let (mut app, force, ways, dt) = wall_and_belt(mass);
    let holds = ways[0].0.force.min(ways[1].0.force);
    app.world_mut().resource_mut::<Asking>().0 = Some(Pressing {
        force: Vec3::Z * (4.0 * holds) as f32,
        ..force
    });
    app.update();
    let kept = -f64::from(app.world().get::<LinearVelocity>(force.body).unwrap().0.z * mass);
    assert!(
        // The body's speed is six substeps' additions of the kept force's share, each rounded
        // half an ulp of a speed no greater than the result (3 ε); the force, the step and
        // the product with the mass round once each (under 2 ε more); twice that.
        (kept - holds * dt).abs() < 10.0 * f64::from(f32::EPSILON) * holds * dt,
        "the body keeps {kept} N·s of the {} N·s the cell returns",
        holds * dt
    );
    assert!(app.world().resource::<BoundAccount>().freed.is_empty());
}

/// Invariant: a belt's force on standing cells is counted and spent by the rule a contact
/// point's is (the force itself differs: the whole asked force, `Point::Asked`): the cells
/// take what they returned times the belt's advance into them, and leave on the step that
/// spends the way's work, not before and not after. A hull whose belts ride onto standing
/// matter relies on it; the belt's force has no solver point to be read from. Mutants: the
/// belt's points not counted (the cells never leave); cells freed by the press alone (they
/// leave on the first tick); a way spent on the counted work alone (the last step is rationed
/// to the work left and the belt keeps less than it pressed with, so the count closes on the
/// way's work over several more ticks). Fixture: a body too heavy for the force to slow,
/// advancing at 2 mm/s under half the least force any way of the cell holds, so the belt
/// keeps its whole force whichever way is priced and each tick does `F v dt`; the work is one
/// count on the cell, so the way spent first is the least in work, whatever it holds, due on
/// tick `W / (F v dt)`, rounded up.
#[test]
fn cells_a_belt_advances_into_leave_on_the_step_that_spends_their_work() {
    let (mut app, force, ways, dt) = wall_and_belt(1e9);
    let pressing = 0.5 * ways[0].0.force.min(ways[1].0.force);
    let (least, leaves) = (ways.iter())
        .min_by(|(a, _), (b, _)| a.work.total_cmp(&b.work))
        .unwrap();
    let advance = 0.002;
    (app.world_mut().entity_mut(force.body)).insert(LinearVelocity(Vec3::Z * advance as f32));
    app.world_mut().resource_mut::<Asking>().0 = Some(Pressing {
        force: Vec3::Z * pressing as f32,
        ..force
    });
    let due = least.work / (pressing * advance * dt);
    // A cell freed by the press alone leaves on the first step; the work must be due later, or
    // that mutant leaves on the step the work is due and passes.
    assert!(
        due > 1.0,
        "fixture: the work must span more than one step, {due}"
    );
    let mut ticks = 0.0;
    while app.world().resource::<BoundAccount>().freed.is_empty() {
        app.update();
        ticks += 1.0;
        assert!(
            ticks <= due.ceil(),
            "the cell stands past its work, {due} ticks"
        );
    }
    let freed: Vec<usize> = (app.world().resource::<BoundAccount>().freed.iter())
        .map(|&(_, c)| usize::from(c))
        .collect();
    assert!(
        ticks == due.ceil() && freed == *leaves,
        "cells {freed:?} left after {ticks} ticks; the work is due after {due}"
    );
}

/// Invariant: every unit's result comes back once, in the units' order, whichever worker claimed
/// which. [`bound`] hands the bounds to the solver in the units' order, so a result out of place
/// bounds one block's points at another's price. Mutants: results committed in the order the
/// workers claimed them, a unit dropped or priced twice. Fixture: [`PARALLEL_UNITS`] units, so
/// every pool of two or more threads opens a region, each waiting until the next has started,
/// so no worker claims two in a row and the workers' claims interleave.
#[test]
fn claimed_units_come_back_in_their_order_on_any_pool() {
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};
    let units: Vec<usize> = (0..PARALLEL_UNITS).collect();
    for threads in [1, 2, 4] {
        let pool = bevy::tasks::TaskPoolBuilder::new()
            .num_threads(threads)
            .build();
        let started: Vec<AtomicBool> = units.iter().map(|_| AtomicBool::new(false)).collect();
        let priced = std::sync::atomic::AtomicUsize::new(0);
        let done = claimed(&pool, &units, &Parallel::default(), |&unit, _| {
            started[unit].store(true, Ordering::SeqCst);
            priced.fetch_add(1, Ordering::SeqCst);
            if threads > 1 && unit + 1 < units.len() {
                let deadline = Instant::now() + Duration::from_secs(10);
                while !started[unit + 1].load(Ordering::SeqCst) {
                    assert!(
                        Instant::now() < deadline,
                        "fixture: another worker claims unit {}",
                        unit + 1
                    );
                    std::thread::yield_now();
                }
            }
            unit
        });
        assert_eq!(done, units, "{threads} threads");
        assert_eq!(priced.into_inner(), units.len(), "{threads} threads");
    }
}

/// Fixture: the fixture wall (owner one) and a second at 10 m along x (owner two), each pressed
/// by bodies of 50 kg moving into it at 0.3 m/s with a sideways drift and held to it by 100 N
/// with a sideways part, so a block is pushed along its travel, its force and its face: on the
/// first, a body of two 0.4 m cubes in the second and fifth columns of cells (two blocks), a box
/// over two cells of the top course and a 0.4 m cube on the first column's third course; on the
/// second, two 0.6 m boxes; and a ball off the
/// second wall's top corner, 46 mm clear of it, whose bounds meet the wall's. Returns the app
/// after four ticks and the two owners.
fn pressed_walls() -> (App, [Entity; 2]) {
    let kind = wall_construction(WALL, [6, 4, 1], "Brick", schema::SurfaceFrame::Upright);
    let (mut app, first) = composed_kind(false, &kind);
    let second = {
        let world = app.world_mut();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        let root = crate::construction::spawn(
            &mut commands,
            &kind,
            crate::scatter::MapInstance {
                id: "house_0002".to_owned(),
                ordinal: 4,
            },
            Isometry3d::from_translation(Vec3::X * 10.0),
            Site::Level,
        );
        queue.apply(world);
        root
    };
    for _ in 0..3 {
        app.update();
    }
    let cube = |side: f32| Collider::cuboid(side, side, side);
    let face = -WALL.z / 2.0;
    let bodies = [
        (
            Collider::compound(vec![
                (Vec3::X * -1.5, Quat::IDENTITY, cube(0.4)),
                (Vec3::X * 1.5, Quat::IDENTITY, cube(0.4)),
            ]),
            Vec3::new(0.0, 0.9, face - 0.195),
            Vec3::new(0.1, 0.05, 0.3),
            Vec3::new(-40.0, 0.0, 100.0),
        ),
        (
            Collider::cuboid(0.8, 0.4, 0.4),
            Vec3::new(0.0, 2.0, face - 0.195),
            Vec3::new(-0.1, 0.0, 0.3),
            Vec3::new(30.0, 0.0, 100.0),
        ),
        (
            cube(0.4),
            Vec3::new(-2.5, 1.5, face - 0.195),
            Vec3::new(0.05, -0.05, 0.3),
            Vec3::new(25.0, 10.0, 100.0),
        ),
        (
            cube(0.6),
            Vec3::new(9.0, 0.9, face - 0.295),
            Vec3::new(0.05, 0.1, 0.3),
            Vec3::new(0.0, -30.0, 100.0),
        ),
        (
            cube(0.6),
            Vec3::new(11.5, 1.6, face - 0.295),
            Vec3::new(-0.1, 0.0, 0.3),
            Vec3::new(20.0, 20.0, 100.0),
        ),
        (
            Collider::sphere(0.3),
            Vec3::new(13.2, WALL.y + 0.2, face - 0.2),
            Vec3::ZERO,
            Vec3::ZERO,
        ),
    ];
    for (collider, at, velocity, force) in bodies {
        app.world_mut().spawn((
            RigidBody::Dynamic,
            Position(at),
            Rotation::default(),
            collider,
            Mass(50.0),
            NoAutoMass,
            piece_layers(),
            LinearVelocity(velocity),
            ConstantForce(force),
            SleepingDisabled,
        ));
    }
    for _ in 0..4 {
        app.update();
    }
    (app, [first, second])
}

/// Invariant: walking only the touching pairs meets every point on a standing cell that walking
/// every active pair meets, in the same order: an active pair that does not touch holds no
/// manifold. Every bound the step hands the solver relies on it: a point the gather misses
/// stays rigid under a body its cells cannot stop. Mutant: the gather dropping a touching pair,
/// or reading a flag set on fewer pairs than touch. Fixture: [`pressed_walls`], whose ball
/// holds an active pair that does not touch.
#[test]
fn the_gather_meets_every_touch_walking_every_active_pair_meets() {
    let (mut app, owners) = pressed_walls();
    let (gathered, walked, untouched) = (app.world_mut())
        .run_system_once(|p: BoundContacts| {
            let mut walked = Touched::new();
            for pair in p.contacts.iter_active() {
                p.meet(pair, &mut walked);
            }
            let untouched = (p.contacts.iter_active())
                .filter(|pair| {
                    let mut bodies = [pair.body1, pair.body2].into_iter().flatten();
                    !pair.is_touching() && bodies.any(|body| p.owners.contains(body))
                })
                .count();
            (p.gather(), walked, untouched)
        })
        .unwrap();
    assert!(
        untouched > 0 && owners.iter().all(|owner| gathered.contains_key(owner)),
        "fixture: an owner's active pair does not touch ({untouched}), and both owners are \
         pressed: {:?}",
        gathered.keys()
    );
    assert_eq!(gathered, walked);
}

/// The stage run once on `app` on a fresh `Pressed`, `Bounds` and `Stages`, on a pool of
/// `threads`: returns how many units it priced.
fn bound_once(app: &mut App, threads: usize) -> u64 {
    let pool = bevy::tasks::TaskPoolBuilder::new()
        .num_threads(threads)
        .build();
    let world = app.world_mut();
    world.insert_resource(Pressed::default());
    world.insert_resource(Bounds::default());
    world.insert_resource(Stages::default());
    (world.run_system_once(move |mut p: BoundContacts| bound(&mut p, &pool))).unwrap();
    let counts = serde_json::to_value(world.resource::<Stages>().take_counts()).unwrap();
    counts["seam_units"].as_u64().unwrap()
}

/// Invariant: what the stage writes, the points and blocks each owner is pressed by (`Pressed`)
/// and the groups and budgets the solver bounds them by (`Bounds`), is the same bit for bit on
/// any pool ([`bound`] says why). The solve, `release` and its account read them; same law, same
/// answer on a host of any core count. Mutant: results committed in the order workers claimed
/// them, whenever two workers share the units (`claimed_units_come_back_in_their_order_on_any_pool`
/// forces it). Fixture: [`pressed_walls`], read in Debug form, which writes every float exactly;
/// the shape it promises, and units enough to open a region, are asserted.
#[test]
fn the_seam_writes_the_same_on_any_pool() {
    let (mut app, _) = pressed_walls();
    let mut written = Vec::new();
    for threads in [1, 2, 4] {
        let units = bound_once(&mut app, threads);
        assert!(
            units >= PARALLEL_UNITS as u64,
            "fixture: {units} units open no region"
        );
        let world = app.world();
        let pressed = world.resource::<Pressed>();
        let blocks = || pressed.0.values().flat_map(|press| &press.blocks);
        let bodies_on = |press: &Press| {
            let bodies: BTreeSet<Entity> = press.blocks.iter().map(|block| block.body).collect();
            bodies.len()
        };
        let blocks_of = |press: &Press, body: Entity| {
            (press.blocks.iter())
                .filter(|block| block.body == body)
                .count()
        };
        assert!(
            pressed.0.len() == 2
                && pressed.0.values().any(|press| bodies_on(press) >= 2)
                && (pressed.0.values())
                    .any(|press| (press.blocks.iter()).any(|b| blocks_of(press, b.body) >= 2))
                && blocks().any(|block| block.gives.len() >= 2),
            "fixture: two owners, one pressed by two bodies, a body on two blocks, a block giving \
             along two pushes: {pressed:?}"
        );
        written.push(format!("{pressed:?}\n{:?}", world.resource::<Bounds>()));
    }
    assert!(
        written.iter().all(|one| *one == written[0]),
        "the pools of 1, 2 and 4 threads wrote:\n{}",
        written.join("\n\n")
    );
}

/// Invariant: every give the stage writes on a block is what that block's own cells give along
/// the give's push. [`bound`] pairs results with blocks by position alone, its unit list and its
/// commit walk each in the units' order; the solver bounds a block's points at its gives, so a
/// list and a walk that disagree bound one block at another's price. Mutant: the unit list
/// walking a body's blocks in another order than the commit. Fixture: [`pressed_walls`] on a
/// pool of two, with a body on two written blocks (asserted), which that mutant swaps.
#[test]
fn each_written_block_holds_the_gives_of_its_own_cells() {
    let (mut app, _) = pressed_walls();
    bound_once(&mut app, 2);
    let world = app.world_mut();
    let pressed = world.remove_resource::<Pressed>().unwrap();
    assert!(
        (pressed.0.values()).any(|press| {
            let on = |body| press.blocks.iter().filter(move |block| block.body == body);
            (press.blocks.iter()).any(|block| on(block.body).count() >= 2)
        }),
        "fixture: a body on two written blocks: {pressed:?}"
    );
    let misplaced = (world.run_system_once(move |mut owners: Query<&mut Breakage>| {
        let mut scratch = Scratch::default();
        let mut misplaced = Vec::new();
        for (&root, press) in &pressed.0 {
            let mut owner = owners.get_mut(root).unwrap();
            let standing = standing(&mut owner);
            for block in &press.blocks {
                for (given, _) in &block.gives {
                    let own = standing.give_along(&block.cells, given.push, &mut scratch);
                    if own.as_ref() != Some(given) {
                        misplaced.push((block.body, block.cells.clone(), given.clone()));
                    }
                }
            }
        }
        misplaced
    }))
    .unwrap();
    assert!(
        misplaced.is_empty(),
        "gives written on blocks whose cells give otherwise: {misplaced:?}"
    );
}

/// Invariant: the block law parts no intact section but one to buried matter, which stays a face
/// ([`Standing::joins`]). A body that presses a standing length of a member presses the member's
/// run as one block ([`Standing::blocks`]), and every way that block gives along any axis, a
/// body's ([`Standing::give_along`]) and a belt's at a creep, a drive and a ram
/// ([`Standing::give_to_belt`]), leaves with cells that hold every intact section they meet to
/// standing matter that is no ground. A seam the bake did not record as a section is a face,
/// however it lies to the grain. The release separates a leaving plug's faces ([`cut`]) and
/// charges a block with its cells' work ([`settle`]); the kernel relies on being a section's only
/// asker (`fracture::parts::Kernel::hold`). Mutants: the nearest length pressed alone, a gather
/// not closed over sections; a walk that takes a length behind the pressed cells without its run,
/// under which the fence's plinth pressed up parts its sill and boards at their sections; a run
/// joined into buried matter; a seam read as a section by its angle. Corpus, chosen by class:
/// every shipped construction with a section, its sectioned members cut only across their grain
/// and clear of the soil (asserted), some plug walking a cut member no press reached; and a
/// fixture post ([`post`]).
#[test]
fn the_block_law_parts_no_intact_section() {
    for (bond, run) in [
        (schema::Bond::Section, vec![1, 2]),
        (schema::Bond::Seam, vec![2]),
    ] {
        let mut owner = Breakage::new(post(bond), 0);
        let standing = standing(&mut owner);
        assert!(
            standing.structure.buried(0) && !standing.structure.buried(1),
            "fixture: the post's foot alone is buried"
        );
        assert_eq!(standing.blocks(&[2]), [run], "the post bonded {bond:?}");
    }
    let corpus: Vec<_> = (crate::construction::tests::shipped_library().kinds.values())
        .filter(|kind| (0..kind.structure.joints.len()).any(|j| kind.structure.section(j)))
        .cloned()
        .collect();
    assert!(
        !corpus.is_empty(),
        "premise: a shipped construction has a section"
    );
    let (scratch, mut walked) = (&mut Scratch::default(), 0);
    for kind in corpus {
        let id = kind.asset.id.clone();
        let mut owner = Breakage::new(kind, 0);
        let standing = standing(&mut owner);
        let (structure, state) = (standing.structure, standing.state);
        let count = structure.chunks.len();
        let member = |c: usize| -> Vec<usize> {
            (0..count)
                .filter(|&d| structure.part_of[d] == structure.part_of[c])
                .collect()
        };
        let inside = |j: usize| {
            let joint = &structure.joints[j];
            matches!(joint.b, Side::Chunk(b) if structure.part_of[joint.a] == structure.part_of[b])
        };
        let sectioned = |c: usize| (state.incident(c).iter()).any(|&j| structure.section(j));
        assert!(
            (0..structure.joints.len())
                .filter(|&j| inside(j) && sectioned(structure.joints[j].a))
                .all(|j| structure.section(j))
                && (0..count).all(|c| !(sectioned(c) && structure.buried(c))),
            "fixture: {id}'s sectioned members are cut only across their grain and stand clear \
             of the soil"
        );
        let dt = crate::sim_tick::SIM_STEP.dt_f64();
        for c in (0..count).filter(|&c| state.standing(c) && !structure.buried(c)) {
            let block = if sectioned(c) { member(c) } else { vec![c] };
            assert_eq!(
                standing.blocks(&[c]),
                std::slice::from_ref(&block),
                "{id}: chunk {c}: a pressed length presses its member's run"
            );
            let alongs = [DVec3::X, DVec3::Y, DVec3::Z]
                .into_iter()
                .flat_map(|a| [a, -a]);
            for along in alongs {
                // Fixture closings, m/s: a creep, a drive and a ram.
                for closing in [0.1, 1.0, 10.0] {
                    let push = Push {
                        along,
                        closing,
                        lean: 1.0,
                    };
                    let body = standing.give_along(&block, push, scratch);
                    let belt = standing.give_to_belt(&block, push, dt, scratch);
                    for given in body.into_iter().chain(belt.map(|belt| belt.given)) {
                        let leaving = |d: usize| given.leaves.binary_search(&d).is_ok();
                        walked += usize::from(
                            (given.leaves.iter())
                                .any(|&d| sectioned(d) && block.binary_search(&d).is_err()),
                        );
                        for &l in &given.leaves {
                            for &j in state.incident(l) {
                                let across = structure.joints[j].across(l);
                                let parted = across.is_some_and(|d| {
                                    !leaving(d) && state.standing(d) && !structure.buried(d)
                                }) && !state.separated[j]
                                    && !state.cracked[j]
                                    && structure.section(j);
                                assert!(
                                    !parted,
                                    "{id}: chunk {c} pressed along {along} at {closing} m/s \
                                     leaves by {:?} through section {j}: {:?}",
                                    given.way, given.leaves
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        walked > 0,
        "fixture: a plug walks a cut member no press reached"
    );
}

/// Fixture: a post of three 1 m cubes of the shipped wood laid along its height, its foot from 1 m
/// under grade and anchored mortared, its two joints bonded `bond`: on level ground its lowest
/// length is buried and the two over it clear.
fn post(bond: schema::Bond) -> Arc<ConstructionKind> {
    let along = schema::SurfaceFrame::Grain([0.0, 1.0, 0.0]);
    crate::construction::tests::column_of(-1.0, "mortared", "Wood", along, bond)
}
