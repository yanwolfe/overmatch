//! GUARD for the bounded contact hooks (`vendor/avian3d-0.8.0-overmatch`, `OVERMATCH_PATCH.md`,
//! "Bounded contact") and the game's seam behind them, `crate::avian_ext::reaction_bound`, in the
//! game's building model (game state only). A standing block returns no more than its bonds can
//! and gives when the bodies on it have done its bonds' work (`construction::fracture::bound`), so
//! a group must return its bound over the step and no more, a budget's points must do its work
//! whatever their number and hold nothing once they have, and a point in neither must stay
//! Avian's rigid contact.
//!
//! Fixture throughout: a static slab, no gravity unless a test says so, no friction, and bodies
//! of an isotropic angular inertia, so a body's kinetic energy is `½ m v² + ½ I ω²`.

use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::dynamics::solver::schedule::SubstepSolverSystems;
use avian3d::dynamics::solver::solver_body::{SolverBodies, SolverBodyIndex};
use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::avian_ext::reaction_bound::{self, At, Bounds, Member};

/// Fixture: what every body touching the slab is handed for its points on it, each step.
#[derive(Resource, Clone, Copy, Default)]
struct Hands {
    /// Each point a group of its own, of this bound, N·s.
    each: Option<f32>,
    /// All its points one group, of this bound, N·s, each at lean [`Self::lean`].
    group: Option<f32>,
    /// The lean of the group's members; one when not set.
    lean: Option<f32>,
    /// All its points one budget, of this work less what the points have done, J.
    work: Option<f32>,
    /// How many of its first points the budget leaves out, read alone; none when not set.
    alone: Option<usize>,
}

/// One body's points on the slab as last handed, and their account since the fixture began.
#[derive(Default)]
struct Entry {
    points: Vec<At>,
    /// Its points' own groups ([`Hands::each`]).
    each: Vec<usize>,
    /// What those groups returned over the last step by the seam's own reading
    /// (`Bounds::returned`), N·s.
    returned: f32,
    /// Its group of all its points, and what that returned over the last step by the seam's
    /// own reading (`Bounds::returned`), N·s.
    group: Option<usize>,
    group_returned: f32,
    /// Whether the last step ended with any of its points' own groups short, and with the group
    /// of them all (`Bounds::short`).
    short: [bool; 2],
    /// The work its points have done, J: their budgets' counts, summed as the building model
    /// keeps them (`breakage::bounded::settle`).
    done: f64,
    /// The step, from 1, on which the count reached the hands' work: the step the building
    /// model parts a block on.
    reached: Option<usize>,
}

#[derive(Resource, Default)]
struct Ledger {
    bodies: HashMap<Entity, Entry>,
    steps: usize,
}

#[derive(Resource)]
struct Slab(Entity);

fn hand_over(
    graph: Res<ContactGraph>,
    slab: Res<Slab>,
    hands: Res<Hands>,
    mut bounds: ResMut<Bounds>,
    mut ledger: ResMut<Ledger>,
) {
    for entry in ledger.bodies.values_mut() {
        entry.points.clear();
        entry.each.clear();
    }
    for pair in graph.iter_active() {
        let body = match (pair.body1, pair.body2) {
            (Some(one), Some(other)) if one == slab.0 => other,
            (Some(one), Some(other)) if other == slab.0 => one,
            _ => continue, // Between two bodies: Avian's contact, unread.
        };
        let points = (pair.manifolds.iter().enumerate()).flat_map(|(manifold, points)| {
            (0..points.points.len()).map(move |point| At {
                contact: pair.contact_id,
                manifold,
                point,
            })
        });
        ledger.bodies.entry(body).or_default().points.extend(points);
    }
    let even = |at, lean| Member {
        at,
        lean,
        weight: 1.0,
    };
    for (&body, entry) in &mut ledger.bodies {
        for &at in &entry.points {
            bounds.read(at);
            if let Some(most) = hands.each {
                entry.each.push(bounds.group(vec![even(at, 1.0)], most));
            }
        }
        let lean = hands.lean.unwrap_or(1.0);
        let members = (entry.points.iter().map(|&at| even(at, lean))).collect();
        entry.group = hands.group.map(|most| bounds.group(members, most));
        if let Some(work) = hands.work.filter(|_| entry.reached.is_none()) {
            bounds.budget(
                body,
                entry.points.iter().copied().skip(hands.alone.unwrap_or(0)),
                (f64::from(work) - entry.done) as f32,
            );
        }
    }
}

/// After a step: what each body's points returned and did over it.
fn settle(bounds: Res<Bounds>, hands: Res<Hands>, mut ledger: ResMut<Ledger>) {
    ledger.steps += 1;
    let step = ledger.steps;
    for entry in ledger.bodies.values_mut() {
        entry.returned = entry.each.iter().map(|&group| bounds.returned(group)).sum();
        entry.group_returned = entry.group.map_or(0.0, |group| bounds.returned(group));
        entry.short = [
            entry.each.iter().any(|&group| bounds.short(group)),
            entry.group.is_some_and(|group| bounds.short(group)),
        ];
        entry.done += (entry.points.iter())
            .map(|&at| f64::from(bounds.work(at)))
            .sum::<f64>();
        if hands.work.is_some_and(|work| entry.done >= f64::from(work)) {
            entry.reached.get_or_insert(step);
        }
    }
}

/// Fixture: a body's mass, kg, and its angular inertia about every axis, kg·m².
const INERTIA: f32 = 0.25;

/// The fixture's shapes, by the points each lays on the slab.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// A ball: one point.
    One,
    /// A box face: four.
    Four,
    /// Four box faces side by side: sixteen.
    Sixteen,
}

impl Shape {
    fn collider(self) -> Collider {
        match self {
            Self::One => Collider::sphere(0.5),
            Self::Four => Collider::cuboid(1.0, 1.0, 1.0),
            Self::Sixteen => Collider::compound(
                [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)]
                    .map(|(x, z)| {
                        (
                            Vec3::new(0.25 * x, 0.0, 0.25 * z),
                            Quat::IDENTITY,
                            Collider::cuboid(0.5, 1.0, 0.5),
                        )
                    })
                    .to_vec(),
            ),
        }
    }

    fn points(self) -> usize {
        match self {
            Self::One => 1,
            Self::Four => 4,
            Self::Sixteen => 16,
        }
    }
}

/// The fixture's world: the slab, its upper face at y = 0.5, and the hands.
fn world(hands: Hands) -> App {
    let mut app = super::avian_child_pose_churn::physics_app();
    app.insert_resource(Gravity(Vec3::ZERO))
        .insert_resource(hands)
        .init_resource::<Ledger>()
        .add_systems(
            PhysicsSchedule,
            hand_over
                .after(PhysicsStepSystems::NarrowPhase)
                .before(PhysicsStepSystems::Solver),
        );
    let slab = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Collider::cuboid(4.0, 1.0, 4.0),
            Friction::ZERO,
        ))
        .id();
    app.insert_resource(Slab(slab));
    app
}

/// A body of `shape` and `mass` kg, its lowest point `height` m over the slab's face, moving
/// down at `approach` m/s.
fn body(app: &mut App, shape: Shape, mass: f32, height: f32, approach: f32) -> Entity {
    app.world_mut()
        .spawn((
            RigidBody::Dynamic,
            shape.collider(),
            Mass(mass),
            AngularInertia::new(Vec3::splat(mass * INERTIA)),
            (NoAutoMass, NoAutoAngularInertia, SleepingDisabled),
            Friction::ZERO,
            Position(Vec3::Y * (1.0 + height)),
            LinearVelocity(Vec3::NEG_Y * approach),
        ))
        .id()
}

/// Fixture: a body starts 1 mm into what it rests on, so the first step has its contact.
const INTO: f32 = -0.001;

/// One physics step, settled. The app's first update runs none.
fn step(app: &mut App) {
    if app.world().resource::<Ledger>().steps == 0 {
        app.update();
        app.world_mut().resource_mut::<Ledger>().bodies.clear();
    }
    app.update();
    app.world_mut().run_system_once(settle).unwrap();
}

/// A body's kinetic energy, J.
fn energy(app: &App, body: Entity, mass: f32) -> f64 {
    let linear = app.world().get::<LinearVelocity>(body).unwrap().0;
    let angular = app.world().get::<AngularVelocity>(body).unwrap().0;
    0.5 * f64::from(mass)
        * (linear.as_dvec3().length_squared()
            + f64::from(INERTIA) * angular.as_dvec3().length_squared())
}

fn entry(app: &App, body: Entity) -> &Entry {
    &app.world().resource::<Ledger>().bodies[&body]
}

fn down(app: &App, body: Entity) -> f32 {
    -app.world().get::<LinearVelocity>(body).unwrap().0.y
}

fn substep(app: &App) -> f32 {
    (app.world().resource::<SubstepCount>().0 as f32).recip()
}

/// The f32 rounding of a body's speed over `steps` steps on `points` points, as a fraction of
/// the speed: the solve moves the speed once for each point in each of a substep's two passes,
/// and each move rounds to half an ulp of it. Times the body's momentum it bounds the error of
/// a momentum read from the speed, and times twice its energy that of an energy.
fn rounding(app: &App, points: usize, steps: usize) -> f32 {
    f32::EPSILON * (points * steps) as f32 / substep(app)
}

/// A point read in no budget reads no work, though a budget holds the other points of its
/// manifold: the building model's work account (`breakage::bounded::settle`) reads every point
/// on a standing cell through `Bounds::work`, in a bounded block or not, and adds what it reads
/// to that point's cell. Fixture: a 2 kg box at 1 m/s onto the slab, the last two of its face's
/// four points, one manifold, in a budget of 100 J, more than the box has; the first two read
/// alone. Mutant: a point's share of its budget's count given to its manifold's first record.
#[test]
fn a_point_read_in_no_budget_reads_no_work() {
    let mut app = world(Hands {
        work: Some(100.0),
        alone: Some(2),
        ..default()
    });
    let cube = body(&mut app, Shape::Four, 2.0, INTO, 1.0);
    step(&mut app);
    let (bounds, points) = (app.world().resource::<Bounds>(), &entry(&app, cube).points);
    let works: Vec<f32> = points.iter().map(|&at| bounds.work(at)).collect();
    let manifold = |at: &At| (at.contact, at.manifold);
    assert!(
        points.len() == 4 && points.iter().all(|at| manifold(at) == manifold(&points[0])),
        "the box's face is one manifold of four points: {points:?}"
    );
    assert!(
        works[..2] == [0.0, 0.0] && works[2..].iter().sum::<f32>() > 0.0,
        "the points read alone read no work and the budget's read the box's: {works:?}"
    );
}

/// A bounded point returns its bound over the step, whatever the approach needs, and what its
/// points read as returned is the momentum the body lost; a bound the approach does not reach
/// leaves the contact rigid. Fixture: a 2 kg box closing on the slab at 1 m/s, which a rigid
/// contact stops with 2 N·s through its four face points; each bounded at 0.125 N·s, it loses
/// 0.5 N·s a step. Mutants: the fork's clamp removed (the box stops); the bound given whole to
/// each substep (the loss is the substep count times larger); the reading taken from the last
/// substep alone (it reads the substep count times too little).
#[test]
fn a_bounded_point_returns_its_bound_over_the_step() {
    let (mass, bound, approach) = (2.0_f32, 0.125, 1.0);
    let mut allowed = 0.0;
    let mut run = |each: Option<f32>| {
        let mut app = world(Hands { each, ..default() });
        let cube = body(&mut app, Shape::Four, mass, INTO, approach);
        allowed = rounding(&app, 4, 1) * mass * approach;
        let mut steps = vec![(approach, 0.0)];
        for _ in 0..3 {
            step(&mut app);
            steps.push((down(&app, cube), entry(&app, cube).returned));
        }
        steps
    };
    for free in [None, Some(mass * approach)] {
        let stopped = run(free);
        assert!(
            stopped[3].0 <= 0.0,
            "a contact bounded at {free:?} stops the box: {stopped:?}"
        );
    }
    let bounded = run(Some(bound));
    for pair in bounded.windows(2) {
        let (loss, returned) = ((pair[0].0 - pair[1].0) * mass, pair[1].1);
        assert!(
            (loss - 4.0 * bound).abs() < allowed && (returned - loss).abs() < allowed,
            "each step returns {} N·s and reads it: {bounded:?}",
            4.0 * bound
        );
    }
}

/// A group returns its bound over the step between its points, wherever the load falls: the
/// sum never passes the bound, and a load on some of the points still meets all of it. Relied
/// on by the game's building model, where a block of cells returns what its bonds hold
/// whichever of its faces a body presses. Fixture: a 2,000 kg body closing at 4 m/s on four
/// points and on sixteen, all one group of 100 N·s; a step takes 100 N·s of its momentum.
/// Mutants: each wanting point handed all the group has left (a step takes more than the
/// bound); the bound split evenly among manifolds whatever their points carry.
#[test]
fn a_group_returns_its_bound_over_the_step_whatever_the_split() {
    let (mass, approach, bound) = (2_000.0_f32, 4.0, 100.0);
    for shape in [Shape::Four, Shape::Sixteen] {
        let mut app = world(Hands {
            group: Some(bound),
            ..default()
        });
        let it = body(&mut app, shape, mass, INTO, approach);
        let mut speeds = vec![approach];
        for _ in 0..4 {
            step(&mut app);
            speeds.push(down(&app, it));
        }
        let losses: Vec<f32> = (speeds.windows(2))
            .map(|pair| (pair[0] - pair[1]) * mass)
            .collect();
        let allowed = rounding(&app, shape.points(), 1) * mass * approach;
        assert!(
            losses.iter().all(|&loss| loss <= bound + allowed),
            "{shape:?}: no step returns more than {bound} N·s: {losses:?}"
        );
        // The first step's first substep deals the group before any solve says where the load
        // falls; a later step's starts from what the points carried into it.
        assert!(
            losses[1..].iter().all(|&loss| loss >= bound - allowed),
            "{shape:?}: each later step returns {bound} N·s: {losses:?}"
        );
    }
}

/// A group's bound is on its points' impulses times their leans: members at lean one half
/// return twice the bound between them, and the group reads its bound. The building model
/// relies on it for points that meet a way of giving at an angle
/// (`breakage::bounded::Unpriced::give`): the way holds its strength along the push, not
/// along each point's normal. Fixture: a 2,000 kg body at 4 m/s on four points, one group of
/// 100 N·s at lean 0.5; a step takes 200 N·s. Mutant: the lean's division dropped from the
/// deal (a step takes 100 N·s and the group reads 50).
#[test]
fn a_groups_bound_is_on_its_points_impulses_times_their_leans() {
    let (mass, approach, bound, lean) = (2_000.0_f32, 4.0, 100.0, 0.5);
    let mut app = world(Hands {
        group: Some(bound),
        lean: Some(lean),
        ..default()
    });
    let it = body(&mut app, Shape::Four, mass, INTO, approach);
    step(&mut app);
    let before = down(&app, it);
    step(&mut app);
    let (loss, read) = (
        (before - down(&app, it)) * mass,
        entry(&app, it).group_returned,
    );
    let allowed = rounding(&app, 4, 1) * mass * approach;
    assert!(
        (loss - bound / lean).abs() < allowed && (read - bound).abs() < allowed,
        "a step takes {loss} N·s of {} and the group reads {read} N·s of {bound}",
        bound / lean
    );
}

/// A point in two groups returns the lesser of what they deal it, whichever was named first.
/// The building model relies on it for a point that leans on several ways of giving: it
/// returns no more than the weakest holds. Fixture: a 2,000 kg body at 4 m/s on four points,
/// each a group of its own and all four one group, named in that order; with 10 N·s each and
/// 100 N·s between them a step takes 40 N·s, and with 100 N·s each and 40 N·s between them it
/// takes 40 N·s. Mutant: the later group's deal overwrites the earlier's (the first arm takes
/// 100 N·s).
#[test]
fn a_point_in_two_groups_returns_the_lesser_deal() {
    let (mass, approach) = (2_000.0_f32, 4.0);
    for (each, group) in [(10.0, 100.0), (100.0, 40.0)] {
        let mut app = world(Hands {
            each: Some(each),
            group: Some(group),
            ..default()
        });
        let it = body(&mut app, Shape::Four, mass, INTO, approach);
        step(&mut app);
        let before = down(&app, it);
        step(&mut app);
        let loss = (before - down(&app, it)) * mass;
        let allowed = rounding(&app, 4, 1) * mass * approach;
        assert!(
            (loss - 40.0).abs() < allowed,
            "{each} N·s a point and {group} N·s between them: a step takes {loss} N·s"
        );
    }
}

/// A group reads short where its own bound, or a budget of its points, is why what presses it was
/// not held, and nowhere else. The building model charges a yielding chunk the work of a step that
/// ends short, and of no other (`debris::press`). Fixture: on four points, a 2,000 kg body at 4 m/s,
/// which no bound here stops, and a 2 kg one at 1 m/s, which 100 N·s does. Mutants: a point another
/// group holds lower counted at what it wants (the roomier group reads short); short read off the
/// bound returned whole (a budget spent early reads held).
#[test]
fn a_group_is_short_where_its_own_bound_or_budget_is_what_gave() {
    let (heavy, light) = ((2_000.0_f32, 4.0), (2.0, 1.0));
    for (what, (mass, approach), hands, short) in [
        ("a bound passed", heavy, (None, 100.0, None), [false, true]),
        ("a bound that holds", light, (None, 100.0, None), [false; 2]),
        (
            "the points' own lower",
            heavy,
            (Some(10.0), 100.0, None),
            [true, false],
        ),
        (
            "the points' own higher",
            heavy,
            (Some(100.0), 40.0, None),
            [false, true],
        ),
        (
            "a budget spent",
            heavy,
            (None, 100.0, Some(10.0)),
            [false, true],
        ),
    ] {
        let (each, group, work) = hands;
        let mut app = world(Hands {
            each,
            group: Some(group),
            work,
            ..default()
        });
        let it = body(&mut app, Shape::Four, mass, INTO, approach);
        step(&mut app);
        assert_eq!(entry(&app, it).short, short, "{what}");
    }
}

/// A body with more energy than a budget has left loses that work, whatever the number of its
/// points, and its points count it in the step; they then do no more. The building model's
/// block parts on that count, having cost the body its bonds' work and no more
/// (`breakage::bounded::settle`). Fixture: a 2,000 kg body at 4 m/s, 16,000 J, on a budget of
/// 400 J and no impulse bound. The budget is met in the step's first substep by the first point
/// solved, so no other point's work is estimated, and nothing moves the body between that
/// point's two solves, so the hold its relax solve keeps does what is left: the loss and the
/// count are the budget but for f32 ([`rounding`]). Mutants: the limiter's cut removed (the
/// body stops and loses 16,000 J); a rise in a relax solve kept whole (the same); a budget for
/// each point (four points lose four times one's); the count taken from the impulse and the
/// speed after it alone (MEASURED: it reads 397.5 J of the 400).
#[test]
fn a_body_that_can_pay_loses_the_budget_whatever_its_points() {
    let (mass, approach, work) = (2_000.0_f32, 4.0, 400.0);
    for shape in [Shape::One, Shape::Four, Shape::Sixteen] {
        let mut app = world(Hands {
            work: Some(work),
            ..default()
        });
        let it = body(&mut app, shape, mass, INTO, approach);
        let had = energy(&app, it, mass);
        step(&mut app);
        let (lost, entry) = (had - energy(&app, it, mass), entry(&app, it));
        assert_eq!(entry.points.len(), shape.points(), "fixture: {shape:?}");
        let allowed = 2.0 * f64::from(rounding(&app, shape.points(), 1)) * had;
        assert!(
            (lost - f64::from(work)).abs() < allowed && entry.reached == Some(1),
            "{shape:?} lost {lost} J to a budget of {work} J, reached on step {:?}",
            entry.reached
        );
        assert!(
            (entry.done - lost).abs() < allowed,
            "{shape:?}: its points counted {} J of the {lost} J it lost",
            entry.done
        );
    }
}

/// Two moving bodies closing on each other lose the budget of the points between them, and no
/// more, whatever those points' number. The building model relies on it for a loose chunk breaking
/// under a press (`debris::press`): the chunk moves as its presser does, so what breaks it is the
/// speed they close at, never the presser's own. Fixture: a 200 kg body at rest, clear of the slab
/// and the budget's own, met by one of 20,000 kg at 4 m/s, which stands in the slab's place in the
/// hands ([`Slab`]); the pair can lose 1,584 J of its 160,000 (DERIVED, the reduced mass's). Mutant:
/// a budget's work read off one body's speed (its count passes what the pair loses).
#[test]
fn two_moving_bodies_lose_the_budget_of_the_points_between_them() {
    let (light, heavy, approach, work) = (200.0_f32, 20_000.0_f32, 4.0, 400.0);
    for shape in [Shape::One, Shape::Four, Shape::Sixteen] {
        let mut app = world(Hands {
            work: Some(work),
            ..default()
        });
        let chunk = body(&mut app, shape, light, 1.0, 0.0);
        let presser = body(&mut app, Shape::Four, heavy, 2.0 + INTO, approach);
        app.insert_resource(Slab(presser));
        let pair = |app: &App| energy(app, chunk, light) + energy(app, presser, heavy);
        let had = pair(&app);
        step(&mut app);
        let (lost, entry) = (had - pair(&app), entry(&app, chunk));
        assert_eq!(entry.points.len(), shape.points(), "fixture: {shape:?}");
        let allowed = 2.0 * f64::from(rounding(&app, shape.points(), 1)) * had;
        assert!(
            (lost - f64::from(work)).abs() < allowed
                && (entry.done - lost).abs() < allowed
                && entry.reached == Some(1),
            "{shape:?}: the pair lost {lost} J and the points counted {} J of a budget of {work} \
             J, reached on step {:?}",
            entry.done,
            entry.reached
        );
    }
}

/// A body with less energy than a budget has left is stopped, the budget stands, and the
/// budget's points have done what the body had. The building model relies on it for a loose
/// piece meeting a standing block: its own energy is all it can cost the block's bonds, and it
/// never parts them by arriving. Fixture: a 2 kg body at 1 m/s, 1 J, on a budget of 400 J, on
/// one point and on four. Mutants: a budget counted full by any impulse it bounds; the count taken
/// from the impulse and the speed after it alone (it reads nothing for a stopped body).
#[test]
fn a_body_that_cannot_pay_is_stopped_and_counted_for_what_it_had() {
    let (mass, approach, work) = (2.0_f32, 1.0, 400.0);
    for shape in [Shape::One, Shape::Four] {
        let mut app = world(Hands {
            work: Some(work),
            ..default()
        });
        let it = body(&mut app, shape, mass, INTO, approach);
        let had = energy(&app, it, mass);
        for _ in 0..4 {
            step(&mut app);
        }
        let (has, entry) = (energy(&app, it, mass), entry(&app, it));
        assert!(
            down(&app, it) <= 0.0 && entry.reached.is_none(),
            "{shape:?} is stopped and the budget stands: {} m/s, reached {:?}",
            down(&app, it),
            entry.reached
        );
        // The count is the energy lost through the points. The body keeps what backing out of
        // the fixture's overlap gave it: less than the overlap a step.
        let allowed = 2.0 * f64::from(rounding(&app, shape.points(), 4)) * had;
        let step = app.world().resource::<Time<Fixed>>().timestep();
        let backing = 0.5 * f64::from(mass * (INTO / step.as_secs_f32()).powi(2));
        assert!(
            (entry.done - (had - has)).abs() < allowed && has < backing,
            "{shape:?} had {had} J, has {has} J, and its points counted {} J",
            entry.done
        );
    }
}

/// Points held at their group's bound do their budget's work over the steps it takes, whatever
/// their number, and no more. The building model relies on it for a body its block's strength
/// does not stop: the body loses the bonds' work, not the strength times its travel. Fixture: a
/// 2,000 kg body at 4 m/s on a group of 100 N·s a step and a budget of 1,000 J, so a step does
/// about 400 J and the count reaches the budget on the third. Premise: nothing else touches
/// the body, so its points' impulses alone move the speed they close at, and the work the cut
/// leaves a point is the work it does: the loss and the count are the budget but for f32
/// ([`rounding`]; MEASURED: 1,000.01, 999.99 and 1,000.21 J on one, four and sixteen points).
/// Mutant: the limiter's cut removed, the budget read between substeps alone (MEASURED: the
/// one point loses 1,178 J).
#[test]
fn points_held_at_their_bound_do_the_budget_whatever_their_number() {
    let (mass, approach, bound, work) = (2_000.0_f32, 4.0, 100.0, 1_000.0);
    for shape in [Shape::One, Shape::Four, Shape::Sixteen] {
        let mut app = world(Hands {
            group: Some(bound),
            work: Some(work),
            ..default()
        });
        let it = body(&mut app, shape, mass, INTO, approach);
        let had = energy(&app, it, mass);
        for _ in 0..3 {
            step(&mut app);
        }
        let (lost, entry) = (had - energy(&app, it, mass), entry(&app, it));
        let allowed = 2.0 * f64::from(rounding(&app, shape.points(), 3)) * had;
        assert!(
            (lost - f64::from(work)).abs() < allowed && entry.reached == Some(3),
            "{shape:?} lost {lost} J to a budget of {work} J, reached on step {:?}",
            entry.reached
        );
        assert!(
            (entry.done - lost).abs() < allowed,
            "{shape:?}: its points counted {} J of the {lost} J it lost",
            entry.done
        );
    }
}

/// Fixture: the pressed pair, a light box on the slab under a heavy one, both closing at
/// [`APPROACH`] m/s: the light box's mass and the heavy box's, kg, the approach, and the group
/// of the light box's points, N·s a step.
const LIGHT: f32 = 2.0;
const HEAVY: f32 = 2_000.0;
const APPROACH: f32 = 4.0;
const BOUND: f32 = 100.0;

/// Fixture: what the pressed pair did, substep by substep: what the light box's budget had left
/// at each substep's start, J, and what its points held at the substep's end, N·s; and the work
/// done at the contact between the boxes, J, each point's impulse at the mean of its closing
/// speeds at the substep's start and end, the form that counts the budget's points
/// (`reaction_bound`'s module doc).
#[derive(Resource)]
struct Pair {
    light: Entity,
    heavy: Entity,
    substeps: Vec<(f32, f32)>,
    between: f64,
    /// Each box's linear and angular velocity at the last substep's end.
    last: [(Vec3, Vec3); 2],
}

/// After each substep's last solve: the light box's budget and points, and the work between the
/// boxes ([`Pair`]).
fn record(
    mut pair: ResMut<Pair>,
    ledger: Res<Ledger>,
    graph: Res<ConstraintGraph>,
    bodies: Res<SolverBodies>,
    indices: Query<&SolverBodyIndex>,
) {
    let index = |body| *indices.get(body).expect("the pair is awake");
    let ends = [index(pair.light), index(pair.heavy)];
    let solver = |index| bodies.get(index).expect("an awake body has a solver body");
    let constraints = || (graph.colors.iter()).flat_map(|color| &color.contact_constraints);
    // A point whose manifold has no constraint holds nothing.
    let held = |at: &At| {
        constraints()
            .find(|it| it.contact_id == at.contact && it.manifold_index == at.manifold)
            .map_or(0.0, |it| it.points[at.point].normal_part.impulse)
    };
    let returned = ledger.bodies[&pair.light].points.iter().map(held).sum();
    let left = reaction_bound::left(solver(ends[0]));
    let now = ends.map(|index| {
        (
            solver(index).linear_velocity,
            solver(index).angular_velocity,
        )
    });
    let (last, mut between) = (pair.last, 0.0);
    for constraint in constraints() {
        let (Some(one), Some(two)) = (
            ends.iter().position(|&end| end == constraint.body_index1),
            ends.iter().position(|&end| end == constraint.body_index2),
        ) else {
            continue; // On the slab: the budget counts it.
        };
        for point in &constraint.points {
            let closing = |speeds: [(Vec3, Vec3); 2]| {
                let at =
                    |(linear, angular): (Vec3, Vec3), anchor: Vec3| linear + angular.cross(anchor);
                (at(speeds[one], point.anchor1) - at(speeds[two], point.anchor2))
                    .dot(constraint.normal)
            };
            between += f64::from(point.normal_part.impulse)
                * 0.5
                * f64::from(closing(last) + closing(now));
        }
    }
    pair.substeps.push((left, returned));
    pair.between += between;
    pair.last = now;
}

/// The pressed pair ([`LIGHT`]), the light box's points in their group on a budget of `work` J,
/// recorded ([`Pair`]). Face to face, the boxes touch at as many points as the light box has on
/// the slab.
fn pressed(shape: Shape, work: f32) -> App {
    let mut app = world(Hands {
        group: Some(BOUND),
        work: Some(work),
        ..default()
    });
    let light = body(&mut app, shape, LIGHT, INTO, APPROACH);
    let heavy = body(&mut app, Shape::Four, HEAVY, 1.0 + 2.0 * INTO, APPROACH);
    let start = (Vec3::NEG_Y * APPROACH, Vec3::ZERO);
    app.insert_resource(Pair {
        light,
        heavy,
        substeps: Vec::new(),
        between: 0.0,
        last: [start; 2],
    })
    .add_systems(SubstepSchedule, record.after(SubstepSolverSystems::Damping));
    app
}

/// The pressed pair's kinetic energy, J.
fn pair_energy(app: &App) -> f64 {
    let pair = app.world().resource::<Pair>();
    energy(app, pair.light, LIGHT) + energy(app, pair.heavy, HEAVY)
}

/// The pressed pair ([`pressed`]) on `shape`, after `steps` steps from `had` J: it lost the light
/// box's count and the work at the contact between the boxes, but for f32 ([`rounding`]).
fn assert_pair_lost_the_count(app: &App, shape: Shape, steps: usize, had: f64, case: &str) {
    let pair = app.world().resource::<Pair>();
    let (lost, done) = (had - pair_energy(app), entry(app, pair.light).done);
    let allowed = 2.0 * f64::from(rounding(app, 2 * shape.points(), steps)) * had;
    assert!(
        (lost - done - pair.between).abs() < allowed,
        "{case}: the pair lost {lost} J, the light box's points did {done} J and the contact \
         between the boxes {} J",
        pair.between
    );
}

/// A heavy body pressing a light one against the slab loses the budget of the light one's
/// points, though the light body alone has a fraction of it, whatever the number of its
/// points. The building model relies on it for a loose piece driven into a standing block: the
/// block gives to whatever does the work through the piece, and costs it the bonds' work.
/// Fixture: the pressed pair ([`pressed`]) on four points and on sixteen, on a budget of
/// 1,000 J; a step does about 400 J, so the count is due on the third. The substep that reaches
/// the budget may pass it, by at most that substep's work at the impulses its points held (the
/// design narrative, "Overshoot within one substep"). Premise of that bound: the points return
/// at most the group's bound a substep, closing no faster than the approach. The pair's energy
/// is counted too: it loses the count and the work at the contact between the boxes, each
/// impulse at the mean of its speeds ([`Pair`]), but for f32 ([`rounding`]). Premise: no
/// substep's signed sum is negative here, so the floor takes nothing off the count. What the
/// contact between the boxes takes is Avian's (the design narrative, "Residuals of the form",
/// the driven light piece, where a far heavier driver is too). Mutants: the work judged against
/// the pressed body's own energy (the budget is never met and the heavy box stops, losing
/// 16,000 J); the limiter's cut removed (MEASURED: the points do 1,122 J); the count read at the
/// substep's end speed alone (the points' work in the substeps where the light box is stopped
/// goes uncounted).
#[test]
fn a_light_body_pressed_by_a_heavy_one_costs_the_pair_the_budget() {
    let work = 1_000.0;
    for shape in [Shape::Four, Shape::Sixteen] {
        let mut app = pressed(shape, work);
        let had = pair_energy(&app);
        for _ in 0..3 {
            step(&mut app);
        }
        let entry = entry(&app, app.world().resource::<Pair>().light);
        let done = entry.done;
        let a_substep = f64::from(BOUND * substep(&app) * APPROACH);
        assert!(
            entry.reached == Some(3)
                && done >= f64::from(work)
                && done < f64::from(work) + a_substep,
            "{shape:?}: the light box's points did {done} J of a budget of {work} J, reached \
             on step {:?}",
            entry.reached
        );
        assert_pair_lost_the_count(&app, shape, 3, had, &format!("{shape:?}"));
    }
}

/// A budget whose count passes its work returns nothing from the next substep on, and all of its
/// count is work the bodies did. The building model frees a block on its count
/// (`breakage::bounded::settle`) and relies on both: a block whose bonds have done their work
/// holds nothing more, and its count is the work done on it. The count passes the work by at most
/// that substep's work at the impulses its points held (why: `reaction_bound`'s module doc,
/// **Work**). Fixture: the pressed pair ([`pressed`]) on four points and on sixteen, on budgets of
/// 10 J and 100 J, read over the first step: each is passed inside it with substeps behind it
/// (MEASURED: in its first substep and in its fourth). Mutants: the overdraw forgotten by
/// `account`, the count stopped at what the budget had left (the pair loses past the count and the
/// boxes' work); the cut left to the next relax solve, a spent budget's biased solve keeping what
/// it found (the relax solve keeps it as a hold, and the points return it).
#[test]
fn an_overdraw_is_spent_at_the_next_biased_solve() {
    for shape in [Shape::Four, Shape::Sixteen] {
        for work in [10.0_f32, 100.0] {
            let mut app = pressed(shape, work);
            let had = pair_energy(&app);
            step(&mut app);
            let case = format!("{shape:?} on {work} J");
            assert_pair_lost_the_count(&app, shape, 1, had, &case);
            let pair = app.world().resource::<Pair>();
            let entry = entry(&app, pair.light);
            // The substep that passed the budget: the next opened with less than nothing left.
            let passed = (pair.substeps.windows(2))
                .position(|it| it[0].0 > 0.0 && it[1].0 < 0.0)
                .unwrap_or_else(|| {
                    panic!(
                        "{case}: fixture: the budget is passed inside the step, with substeps \
                         behind it: {:?}",
                        pair.substeps
                    )
                });
            let after = &pair.substeps[passed + 1..];
            assert!(
                entry.reached == Some(1) && after.iter().all(|&(_, held)| held == 0.0),
                "{case}: passed in substep {}, reached on step {:?}, held after: {:?}",
                passed + 1,
                entry.reached,
                pair.substeps
            );
        }
    }
}

/// Fixture: the gravity of the test at rest, m/s².
const GRAVITY: f32 = 9.81;

/// A body at rest on the slab, and a light body a heavy one holds still against it, do no work
/// over many steps, and their budgets stand, however hard they press. The building model
/// relies on it for everything that stands or lies on standing cells: rest never parts a
/// block. Fixture: under gravity, a 2,000 kg box on the slab, and a 2 kg box under a 2,000 kg
/// one; a budget of 100 J on the points on the slab, read for one second after one to settle.
/// The allowance: a substep's gravity adds `g dt / substeps` to the speed and the points take
/// it back, each move rounding it ([`rounding`]), so a substep ends within that rounding of
/// rest and its points, which return the weight's impulse `m g dt / substeps`, do at most
/// that impulse times the residual speed. Mutants: the cut taken at the least impulse that
/// would do the work left, where the solve found a greater one that does none (the light
/// box's points hold the heavy one's weight, and at a lesser impulse the light box alone
/// would fly into the slab and do work on it); the limiter reading no speed from before the
/// substep's forces (the weight's impulse is judged at the speed gravity added alone).
#[test]
fn a_body_at_rest_or_held_still_does_no_work() {
    let work = 100.0;
    for held in [false, true] {
        let mut app = world(Hands {
            work: Some(work),
            ..default()
        });
        app.insert_resource(Gravity(Vec3::NEG_Y * GRAVITY));
        let (lower, weight) = if held {
            let lower = body(&mut app, Shape::Four, 2.0, INTO, 0.0);
            body(&mut app, Shape::Four, 2_000.0, 1.0 + 2.0 * INTO, 0.0);
            (lower, 2_002.0)
        } else {
            (body(&mut app, Shape::Four, 2_000.0, INTO, 0.0), 2_000.0)
        };
        for _ in 0..crate::sim_tick::seconds(1) {
            step(&mut app);
        }
        let settled = entry(&app, lower).done;
        for _ in 0..crate::sim_tick::seconds(1) {
            step(&mut app);
        }
        let entry = entry(&app, lower);
        let step = app.world().resource::<Time<Fixed>>().timestep();
        let added = GRAVITY * step.as_secs_f32() * substep(&app);
        let allowed =
            rounding(&app, 4, crate::sim_tick::seconds(1) as usize) * weight * added * added;
        assert!(
            entry.done - settled < f64::from(allowed) && entry.reached.is_none(),
            "held {held}: the points did {} J over one second at rest, reached {:?}",
            entry.done - settled,
            entry.reached
        );
    }
}

/// A budget's count for a substep is the signed sum of its points' work: a point the solve
/// pushes while the bodies part there takes from what the others did. The building model
/// relies on it for a piece a heavier body drives into a block: the block's bonds are charged
/// no more than the pair lost. Points of both signs inside one substep need a driver solved
/// before the piece's points (MEASURED: on 400 arms of one body falling and turning on the
/// slab, flooring each point first moved no count by a thousandth). Fixture: a 2 kg box on
/// sixteen points 5 cm into the slab under a 2,000 kg box 5 cm into it, both at 0.25 m/s, the
/// points in a group of 100 N·s a step on a budget far over the pair's energy, read over the
/// first step. Premises: the contact between the two boxes gives the pair no energy; pushing
/// the two overlaps out gives it none either; and no substep's signed sum is negative here,
/// so the floor per substep takes nothing off the pair's loss (MEASURED: the count is 20.92 J
/// of the 21.28 J the pair lost). Mutant: each point's work floored before the sum (MEASURED:
/// 23.02 J).
#[test]
fn a_driven_pieces_count_is_no_more_than_the_pair_lost() {
    let (light, heavy, into, approach) = (2.0_f32, 2_000.0, 0.05, 0.25);
    let mut app = world(Hands {
        group: Some(100.0),
        work: Some(1.0e6),
        ..default()
    });
    let piece = body(&mut app, Shape::Sixteen, light, -into, approach);
    let driver = body(&mut app, Shape::Four, heavy, 1.0 - 2.0 * into, approach);
    let energy = |app: &App| energy(app, piece, light) + energy(app, driver, heavy);
    let had = energy(&app);
    step(&mut app);
    let (lost, done) = (had - energy(&app), entry(&app, piece).done);
    let allowed = 2.0 * f64::from(rounding(&app, 16 + 4, 1)) * had;
    assert!(
        done > 0.0 && done < lost + allowed,
        "the pair lost {lost} J and the piece's points counted {done} J"
    );
}

/// A body that keeps paying reaches a budget's work exactly, within a few steps of coming
/// within rounding of it: the building model parts a block on `taken >= work` with no
/// allowance (`fracture::bound::Price::spent`). Each step hands the points what is left; the
/// count meets it but for a step's rounding of the points' moves ([`rounding`]), a fraction
/// `ε32 · points · substeps` of what was handed at most, so what is left shrinks by that
/// factor a step, and it is gone when it passes under the grain of the f64 the work is kept
/// in: `ln ε64 / ln(ε32 · points · substeps)` steps, rounded up (DERIVED, at six substeps: 3
/// on one point and on four, 4 on sixteen; MEASURED over 540 budgets: none in 479, one step
/// in 61, never more). Fixture: a 2,000 kg body at 4 m/s, free and held at 100 N·s a step, on
/// budgets that measured one step late and on ones that measured none. Mutant: a count that
/// drops what rounding left (the remainder never closes).
#[test]
fn a_paying_body_reaches_the_work_exactly_within_the_remainders_bound() {
    let (mass, approach) = (2_000.0_f32, 4.0);
    for (shape, group, work) in [
        (Shape::One, None, 935.29_f32),
        (Shape::One, Some(100.0), 1_122.14),
        (Shape::Four, None, 374.74),
        (Shape::Four, Some(100.0), 1_000.0),
        (Shape::Sixteen, Some(100.0), 1_533.21),
    ] {
        let mut app = world(Hands {
            group,
            work: Some(work),
            ..default()
        });
        let it = body(&mut app, shape, mass, INTO, approach);
        let grain = rounding(&app, shape.points(), 1);
        let bound = (f64::EPSILON.ln() / f64::from(grain).ln()).ceil() as usize;
        let mut near = None;
        for n in 1..=32 {
            step(&mut app);
            let left = f64::from(work) - entry(&app, it).done;
            if near.is_none() && left <= f64::from(grain * work) {
                near = Some(n);
            }
            if entry(&app, it).reached.is_some() {
                break;
            }
        }
        let (near, reached) = (near, entry(&app, it).reached);
        assert!(
            near.zip(reached)
                .is_some_and(|(near, reached)| reached - near <= bound),
            "{shape:?}, {work} J: within rounding on step {near:?}, reached on {reached:?}; \
             the bound is {bound} steps"
        );
    }
}
