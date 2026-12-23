//! The press on a lone chunk, in the game's building-destruction model (game state only), on the
//! authority's shipped plugins and Avian's own contacts. Fixture throughout: a brick slab across
//! two rests, clear of the placed construction it is a chunk of, and blocks standing on its middle.

use std::sync::Arc;

use super::*;
use crate::construction::ConstructionKind;
use crate::construction::breakage::tests::composed_kind;
use crate::construction::breakage::{
    Entry, Event, LOOSE_GAP_M, Lay, Record, RetirePiece, Site, launch, piece_layers, spawn_piece,
};
use crate::construction::schema::{Bond, SurfaceFrame};
use crate::construction::tests::Column;
use crate::debris::tests::{
    SIDE, other_body, piece, settling, slab, until_asleep, wakes_and_falls,
};
use avian3d::prelude::*;

const DT: f32 = crate::sim_tick::SIM_STEP.dt();
const GRAVITY: f32 = 9.81;
/// Fixture: the slab's two sides and its height, m.
const WIDE: f32 = 2.0;
const THICK: f32 = 0.2;
/// Fixture: each rest's width along the span and its height, m.
const REST: f32 = 0.2;
const RAISED: f32 = 0.5;
/// How high the slab's top lies, m: its contact hull stands back from its bed and its top.
const TOP: f32 = RAISED + THICK - 2.0 * LOOSE_GAP_M;
/// Fixture: a block's sides, m.
const BLOCK: Vec3 = Vec3::new(0.2, 0.2, 0.4);
/// Fixture: a block's mass, kg. The slab holds about 1200 kg at its middle (DERIVED, `P L / 4` and
/// its own weight's `W L / 8` over the brick row's bending strength): one far under it, one that
/// asks for near twice what it holds.
const HELD: f32 = 200.0;
const HEAVY: f32 = 3000.0;
/// Fixture: the slab is the column's middle length.
const SLAB: u16 = 1;
/// Fixture: where the slab lies, clear of the placed construction at the origin.
const AT: Vec3 = Vec3::new(50.0, 0.0, 0.0);

/// The brick column the slab is a length of.
fn column() -> Arc<ConstructionKind> {
    Column {
        base: 0.0,
        attachment: "mortared",
        substance: "Brick",
        frame: SurfaceFrame::Upright,
        bond: Bond::Seam,
        width: WIDE,
        length: THICK,
        taper: 0.0,
    }
    .kind()
}

/// Lays the slab of the column `placed`, of kind `kind`, at `at` across two rests that are bodies of
/// type `rests`.
fn lay_slab(
    app: &mut App,
    kind: &Arc<ConstructionKind>,
    placed: Entity,
    at: Vec3,
    rests: RigidBody,
) -> Entity {
    for side in [-1.0, 1.0] {
        let at = at + Vec3::new(side * (WIDE - REST) / 2.0, RAISED / 2.0, 0.0);
        block(app, rests, at, Vec3::new(REST, RAISED, WIDE), 400.0);
    }
    let placed = app.world().get::<Breakage>(placed).unwrap();
    let (construction, live) = (placed.construction, placed.live.clone());
    let centroid = live.structure.chunks[usize::from(SLAB)].centroid;
    let at = at + Vec3::Y * (RAISED + THICK / 2.0 - LOOSE_GAP_M);
    let root = Transform::from_translation(at - centroid);
    let world = app.world_mut();
    let mut queue = bevy::ecs::world::CommandQueue::default();
    let mut commands = Commands::new(&mut queue, world);
    let group = [usize::from(SLAB)];
    let launch = launch(kind, &live, &group, &[]);
    spawn_piece(&mut commands, kind, (construction, root), &group, launch);
    queue.apply(world);
    (world.query::<(Entity, &Piece)>().iter(world))
        .find(|(_, piece)| piece.construction == construction)
        .expect("the slab is its construction's one piece")
        .0
}

struct Rig {
    app: App,
    slab: Entity,
}

impl Rig {
    /// The slab across two rests that are bodies of type `rests` on fixed ground.
    fn new(rests: RigidBody) -> Self {
        let kind = column();
        let (mut app, placed) = composed_kind(false, &kind);
        sim_plugin(&mut app);
        app.insert_resource(Gravity(Vec3::NEG_Y * GRAVITY));
        app.update(); // Bevy's first update has zero delta: no step.
        block(
            &mut app,
            RigidBody::Static,
            AT - Vec3::Y * 0.5,
            Vec3::new(8.0, 1.0, 8.0),
            1.0,
        );
        let slab = lay_slab(&mut app, &kind, placed, AT, rests);
        Self { app, slab }
    }

    /// A cuboid of `size` m and `mass` kg, its underside's middle `from` the middle of the slab's
    /// top.
    fn place(&mut self, body: RigidBody, from: Vec3, size: Vec3, mass: f32) -> Entity {
        let at = AT + from + Vec3::Y * (TOP + size.y / 2.0);
        block(&mut self.app, body, at, size, mass)
    }

    /// A block of `mass` kg on the slab's middle at `z` m across it, moving down at `speed` m/s.
    fn press(&mut self, z: f32, mass: f32, speed: f32) -> Entity {
        let body = self.place(RigidBody::Dynamic, Vec3::Z * z, BLOCK, mass);
        self.push(body, speed);
        body
    }

    /// Sets `body` moving down at `speed` m/s.
    fn push(&mut self, body: Entity, speed: f32) {
        let mut body = self.app.world_mut().entity_mut(body);
        body.insert(LinearVelocity(Vec3::NEG_Y * speed));
    }

    /// Where the slab lies.
    fn lay(&self) -> Transform {
        let slab = self.app.world().entity(self.slab);
        let (at, turn) = (slab.get::<Position>(), slab.get::<Rotation>());
        Transform::from_translation(at.unwrap().0).with_rotation(turn.unwrap().0)
    }

    fn height(&self, body: Entity) -> f32 {
        self.app.world().get::<Position>(body).unwrap().0.y
    }

    /// How fast `body` moves down, m/s.
    fn fall(&self, body: Entity) -> f32 {
        -self.app.world().get::<LinearVelocity>(body).unwrap().0.y
    }

    /// One step, and the upward impulse it moved into `body`, of `mass` kg, N·s.
    fn step(&mut self, body: Entity, mass: f32) -> f32 {
        let before = self.fall(body);
        self.app.update();
        mass * (before + GRAVITY * DT - self.fall(body))
    }

    fn stands(&self) -> bool {
        self.app.world().get_entity(self.slab).is_ok()
    }

    fn yielding(&self) -> Option<&Yielding> {
        match self.app.world().get::<Strength>(self.slab)? {
            Strength::Whole => None,
            Strength::Yielding(yielding) => Some(yielding),
        }
    }

    /// Steps until the slab yields: a press builds up in it over some steps.
    fn turn(&mut self) {
        for _ in 0..crate::sim_tick::seconds(1) {
            self.app.update();
            if self.yielding().is_some() {
                return;
            }
        }
        panic!("fixture: the press overloads the slab");
    }

    /// Fixture: the slab as an earlier press left it, yielding with none of its work done.
    fn crack(&mut self) {
        let breakage = self.app.world().get::<Breakage>(self.slab).unwrap();
        let (_, sections) = breakage.sections(usize::from(SLAB)).unwrap();
        let material = breakage.live.structure.chunks[usize::from(SLAB)].material;
        let price = sections.work(&material, material.units.unwrap());
        (self.app.world_mut().entity_mut(self.slab)).insert(yielding(price, 0.0));
    }

    /// The most the slab returns its presses over the next step, N·s.
    fn most(&self) -> f32 {
        let yielding = self.yielding().expect("the slab yields");
        (yielding.most).expect("a block that stands on it asks it for more than it holds")
    }

    fn crushed(&self) -> Vec<Lay> {
        (self.app.world().resource::<Record>().entries.iter())
            .filter_map(|entry| match entry.event {
                Event::Crushed(SLAB, lay) => Some(lay),
                _ => None,
            })
            .collect()
    }
}

/// A loose cuboid of `mass` kg that is no piece.
fn block(app: &mut App, body: RigidBody, at: Vec3, size: Vec3, mass: f32) -> Entity {
    app.world_mut()
        .spawn((
            body,
            Position(at),
            Rotation::default(),
            Collider::cuboid(size.x, size.y, size.z),
            ColliderDensity(mass / (size.x * size.y * size.z)),
            piece_layers(),
        ))
        .id()
}

fn yielding(price: f64, taken: f64) -> Strength {
    Strength::Yielding(Yielding {
        price,
        taken,
        most: None,
        named: None,
    })
}

/// A CHUNK ASKED FOR MORE THAN IT HOLDS GIVES UNTIL IT LEAVES, ONCE, WHERE IT LAY. In every step
/// after it turns it returns its press no more than it carries, so the press never gains upward
/// speed, in the step it leaves neither; and it is no obstacle after. What a tank standing on loose
/// matter relies on, and the drawn units on the lay. Mutants: the bound on the presses dropped, or
/// not renewed after its first step; the lay read before the body moved to it.
#[test]
fn an_overloaded_chunk_gives_under_its_press_until_it_leaves() {
    let mut rig = Rig::new(RigidBody::Static);
    let heavy = rig.press(0.0, HEAVY, 0.0);
    let mut gave = 0;
    let mut lay = Transform::IDENTITY;
    for _ in 0..crate::sim_tick::seconds(1) {
        let most = rig.yielding().is_some().then(|| rig.most());
        lay = rig.lay();
        let fell = rig.fall(heavy);
        let returned = rig.step(heavy, HEAVY);
        if let Some(most) = most {
            gave += 1;
            assert!(returned <= most * 1.001, "{returned} N·s past {most}");
            assert!(rig.fall(heavy) >= fell, "the press gained upward speed");
        }
        if !rig.stands() {
            break;
        }
    }
    assert!(!rig.stands(), "the press did the slab's work within 1 s");
    assert!(gave > 1, "fixture: the slab gives over several steps");
    for _ in 0..8 {
        rig.app.update();
    }
    let [crushed] = rig.crushed()[..] else {
        panic!("recorded once: {:?}", rig.crushed());
    };
    let pose = crushed.pose().expect("the authority states a turn");
    assert!(pose.translation.distance(lay.translation) < 0.01);
    assert!(pose.rotation.angle_between(lay.rotation) < 0.03);
    assert!(
        rig.height(heavy) < RAISED + THICK,
        "nothing stands where the slab lay"
    );
}

/// A CHUNK ONCE YIELDING STAYS BOUNDED WHERE IT IS ASKED FOR LESS THAN IT HOLDS: a blow on it later
/// meets what it carries, not a whole chunk. Without it a bounded step, which reads near one, hands
/// the next step a rigid push back out. Mutant: no bound at an overload of one or less.
#[test]
fn a_yielding_chunk_stays_bounded_under_a_press_it_holds() {
    let mut rig = Rig::new(RigidBody::Static);
    rig.crack();
    let held = rig.press(0.0, HELD, 0.0);
    rig.app.update();
    rig.app.update();
    let most = rig.most();
    assert!(
        most > HELD * GRAVITY * DT,
        "fixture: the slab holds the press"
    );
    // DERIVED: stopping it takes twice what the slab may return.
    rig.push(held, 2.0 * most / HELD);
    let returned = rig.step(held, HELD);
    assert!(returned <= most * 1.001, "{returned} N·s past {most}");
}

/// WHAT A YIELDING CHUNK RETURNS IS WHAT IT HOLDS, HOWEVER HARD IT IS PRESSED THERE: its own weight
/// asks for part of its strength, and its presses have the rest. Read too high under a light press,
/// a chunk throws off what falls on it next; too low, it gives under what it would hold. It holds
/// more or less with where its rests bear, which moves while they take the load up, so each press is
/// one the slab holds, read once that is over. Mutants: the presses charged for the chunk's own
/// weight (their push over the overload); one line between two sections' readings.
#[test]
fn what_a_yielding_chunk_returns_is_the_same_under_every_press_it_holds() {
    /// Resolution: over the eight steps in which the rests take the load up (DERIVED, a
    /// three-dimensional model of the solve).
    const SETTLED: usize = 12;
    let returns = [HELD, 2.0 * HELD, 4.0 * HELD].map(|mass| {
        let mut rig = Rig::new(RigidBody::Static);
        rig.crack();
        rig.press(0.0, mass, 0.0);
        for _ in 0..SETTLED {
            rig.app.update();
        }
        rig.most()
    });
    for most in returns {
        let share = most / returns[0];
        assert!((0.95..1.05).contains(&share), "{returns:?} N·s");
    }
}

/// THE BOUND OUTLASTS A STEP THAT READS NO PRESS. A tank's pin comes and goes with its tracks, and a
/// chunk unbounded after each pinned step pushes the tank back up out of it, for ever. Mutant: the
/// bound cleared in a step that gives no reading.
#[test]
fn a_step_that_reads_no_press_keeps_the_bound() {
    let mut rig = Rig::new(RigidBody::Static);
    let heavy = rig.press(0.0, HEAVY, 0.0);
    rig.turn();
    let most = rig.most();
    rig.app.insert_resource(Pins::fixture([heavy]));
    rig.app.update();
    rig.app.insert_resource(Pins::default());
    let returned = rig.step(heavy, HEAVY);
    assert!(returned <= most * 1.001, "{returned} N·s past {most}");
}

/// WHAT LIES ON A CHUNK THAT SOMETHING ELSE BREAKS IS NOT LET INTO IT: a bound on it would spare the
/// chunk nothing. Fixture: the slab's rests lift it against a fixed block over its middle, with near
/// twice what it holds, and a light block lies beside that. Mutant: the presses charged for all the
/// chunk is asked.
#[test]
fn a_piece_on_a_chunk_others_overload_does_not_sink() {
    /// Fixture: what lifts each rest, N.
    const LIFT: f32 = 25_000.0;
    let mut rig = Rig::new(RigidBody::Dynamic);
    let app = &mut rig.app;
    let rests: Vec<Entity> = (app.world_mut())
        .query_filtered::<(Entity, &RigidBody), Without<Piece>>()
        .iter(app.world())
        .filter(|(_, body)| body.is_dynamic())
        .map(|(rest, _)| rest)
        .collect();
    assert_eq!(rests.len(), 2);
    for rest in rests {
        (app.world_mut().entity_mut(rest)).insert(ConstantForce(Vec3::Y * LIFT));
    }
    rig.place(RigidBody::Static, Vec3::ZERO, BLOCK, 1.0);
    let light = rig.press(0.6, 10.0, 0.0);
    let lay = rig.height(light) - rig.height(rig.slab);
    for _ in 0..crate::sim_tick::seconds(1) {
        rig.app.update();
        assert!(rig.stands(), "the light block breaks nothing");
    }
    assert!(rig.yielding().is_some(), "fixture: the slab is overloaded");
    let sunk = lay - (rig.height(light) - rig.height(rig.slab));
    assert!(sunk < 0.005, "it sank {sunk} m into the slab");
}

/// A PRESS UNDER WHAT A YIELDING CHUNK CARRIES TAKES NOTHING FROM IT: the contact stops it, and the
/// matter under it holds. Light traffic would otherwise wear a cracked chunk away. Mutant: every
/// step's work counted.
#[test]
fn a_press_a_yielding_chunk_holds_does_no_work_on_it() {
    let mut rig = Rig::new(RigidBody::Static);
    rig.crack();
    let held = rig.press(0.0, HELD, 0.0);
    rig.app.update();
    rig.app.update();
    // DERIVED: stopping it, over its weight, takes half of what the slab has left.
    let spare = rig.most() - HELD * GRAVITY * DT;
    rig.push(held, 0.5 * spare / HELD);
    for _ in 0..4 {
        rig.app.update();
    }
    assert_eq!(rig.yielding().expect("it stands").taken, 0.0);
    assert!(rig.fall(held).abs() < 0.02, "the slab holds the press");
}

/// TWO PRESSES SPEND ONE CHUNK'S WORK ONCE BETWEEN THEM, AND IT LEAVES AS THEY SPEND IT: the budget
/// is met inside the step, so the chunk returns nothing for the rest of it and falls short of its
/// bound. A chunk kept then renews its budget for ever, and the bodies on it sink in. Mutants: a
/// budget a press; the work met counted only where the whole bound came back.
#[test]
fn two_presses_spend_the_work_once_and_the_chunk_leaves() {
    let mut rig = Rig::new(RigidBody::Static);
    rig.crack();
    let pair = [-0.4, 0.4].map(|z| rig.press(z, HELD, 0.0));
    rig.app.update();
    rig.app.update();
    assert!(rig.stands(), "fixture: the slab holds both");
    let price = rig.yielding().expect("it yields").price;
    // DERIVED: at 10 m/s the slab's bound over a step does ten times its work.
    let speed = 10.0;
    for body in pair {
        rig.push(body, speed);
    }
    rig.app.update();
    // DERIVED: what the contacts took of each, its weight's work less the energy it gained.
    let done: f32 = (pair.iter())
        .map(|&body| {
            let after = rig.fall(body);
            let mean = (speed + after) / 2.0;
            HELD * (speed + GRAVITY * DT - after) * mean
        })
        .sum();
    let share = f64::from(done) / price;
    assert!((0.5..1.5).contains(&share), "{share} of the slab's work");
    rig.app.update(); // What rounding left of the budget.
    assert!(!rig.stands(), "it leaves as its work is done");
}

/// A BODY THAT COMES ONTO A YIELDING CHUNK BESIDE ANOTHER IS HELD FROM WHAT THE OTHER LEAVES: one
/// bound over all that press it, so a light piece never sinks into matter that holds. Mutant: a
/// bound a press, at what each was returned in the last step, which is nothing for the newcomer.
#[test]
fn a_newcomer_is_held_beside_a_press_the_chunk_holds() {
    /// Fixture: its mass, kg, and its speed, m/s: a small part of what the slab has left.
    const LIGHT: (f32, f32) = (10.0, 0.5);
    let mut rig = Rig::new(RigidBody::Static);
    rig.crack();
    rig.press(-0.4, HELD, 0.0);
    rig.app.update();
    rig.app.update();
    let light = rig.press(0.4, LIGHT.0, LIGHT.1);
    let met = rig.height(light);
    for _ in 0..4 {
        rig.app.update();
    }
    assert!(rig.stands());
    assert!(
        met - rig.height(light) < 0.01,
        "it sank {} m",
        met - rig.height(light)
    );
}

/// A LIGHT BODY THAT COMES BESIDE A PRESS PAST WHAT THE CHUNK CARRIES IS HELD: the heavy one comes to
/// rest on its other support and holds on to all the chunk returns, and each of the light one's points
/// needs less than the heavy one's get. The deal is per point: a light body that needs more at one
/// point than they get sinks until the chunk leaves (`avian_ext::reaction_bound`). Fixture: a beam on
/// the slab's middle and past its ends on two fixed footings a little lower. Mutant: a point's need
/// read after the clamp, so a newcomer, returned nothing yet, is dealt nothing.
#[test]
fn a_light_newcomer_is_held_beside_a_press_past_what_the_chunk_carries() {
    /// Fixture: how far under the slab's top the footings stand, m.
    const LOWER: f32 = 0.002;
    /// Over the 7.4 mm a body falls and gives before a contact holds it, kept while the beam asks for
    /// all the slab returns; the mutant sinks the light body 20 mm in its first step on the slab, and
    /// on (DERIVED, a three-dimensional model of the solve).
    const SUNK: f32 = 0.01;
    let mut rig = Rig::new(RigidBody::Static);
    rig.crack();
    for side in [-1.0, 1.0] {
        rig.place(
            RigidBody::Static,
            Vec3::new(0.0, -TOP, side * 1.3),
            Vec3::new(0.4, TOP - LOWER, 0.2),
            1.0,
        );
    }
    let beam = rig.place(
        RigidBody::Dynamic,
        Vec3::ZERO,
        Vec3::new(0.2, 0.2, 3.0),
        HEAVY,
    );
    let from = rig.height(beam);
    for _ in 0..8 {
        rig.app.update();
    }
    let light = rig.place(RigidBody::Dynamic, Vec3::X * 0.4, BLOCK, 10.0);
    let met = rig.height(light);
    for _ in 0..crate::sim_tick::seconds(1) {
        rig.app.update();
    }
    assert!(rig.stands(), "the footings hold what the slab does not");
    for (what, sunk) in [
        ("beam", from - rig.height(beam)),
        ("light block", met - rig.height(light)),
    ] {
        assert!(sunk < SUNK, "the {what} sank {sunk} m");
    }
}

/// A YIELDING CHUNK IS NEVER LET INTO THE LOOSE MATTER IT RESTS ON: only what pushes it down is
/// bounded, and its rests stay Avian's rigid contacts, so pieces under a press keep interacting.
/// Mutant: every point on a moving body in the bound.
#[test]
fn a_yielding_chunk_stays_on_the_loose_bodies_it_rests_on() {
    let mut rig = Rig::new(RigidBody::Dynamic);
    let heavy = rig.press(0.0, HEAVY, 0.0);
    let lay = rig.height(rig.slab);
    let mut gave = 0;
    for _ in 0..crate::sim_tick::seconds(1) {
        gave += usize::from(rig.yielding().is_some());
        rig.step(heavy, HEAVY);
        if !rig.stands() {
            break;
        }
        let sunk = lay - rig.height(rig.slab);
        assert!(sunk < 0.005, "the slab sank {sunk} m into its rests");
    }
    assert!(gave > 1, "fixture: the slab gives over several steps");
}

/// A BLOW THAT LASTS PART OF A STEP TURNS NOTHING YIELDING, THE CHUNK'S OWN OR ONE PASSED DOWN THROUGH
/// WHAT RESTS ON IT: a lone chunk has no law for a blow yet, and its reading must not invent a press
/// from one. The block's stop moves in one step what [`HEAVY`] presses in one, which turns the slab
/// (`an_overloaded_chunk_gives_under_its_press_until_it_leaves`). Mutants: the step's whole impulse
/// read in place of what the contact carries through it; a blow told by its own point's closing
/// speed, which is zero under the block between.
#[test]
fn a_blow_shorter_than_a_step_leaves_a_chunk_whole() {
    for between in [0, 1] {
        let mut rig = Rig::new(RigidBody::Static);
        for layer in 0..between {
            let from = Vec3::Y * BLOCK.y * layer as f32;
            rig.place(RigidBody::Dynamic, from, BLOCK, HELD);
        }
        let from = Vec3::Y * BLOCK.y * between as f32;
        let falling = rig.place(RigidBody::Dynamic, from, BLOCK, HELD);
        rig.push(falling, (HEAVY / HELD - 1.0) * GRAVITY * DT);
        for _ in 0..4 {
            rig.app.update();
            assert!(
                rig.stands() && rig.yielding().is_none(),
                "through {between} blocks"
            );
        }
    }
}

/// A PINNED CHUNK, OR ONE A PINNED BODY PRESSES, GIVES NO VERDICT: a pinned body gives nothing back,
/// so its contacts state no load. The same press turns the chunk once nothing is pinned. Mutants:
/// either pin check dropped.
#[test]
fn a_pin_on_either_side_of_a_press_withholds_the_verdict() {
    let mut rig = Rig::new(RigidBody::Static);
    let heavy = rig.press(0.0, HEAVY, 0.0);
    for pinned in [heavy, rig.slab] {
        rig.app.insert_resource(Pins::fixture([pinned]));
        for _ in 0..3 {
            rig.app.update();
            assert!(rig.stands() && rig.yielding().is_none());
        }
    }
    rig.app.insert_resource(Pins::default());
    rig.app.update();
    assert!(rig.yielding().is_some());
}

/// A CRUSHED CHUNK LEAVES ONCE, BELOW THE FLOOR TOO: one retirement has both causes, and the floor's
/// comes first, for nobody sees what lies there. Two systems would despawn one piece twice. Mutants:
/// a retirement a cause; the crushed cause read first.
#[test]
fn a_crushed_chunk_leaves_once_by_one_cause() {
    #[derive(Resource, Default)]
    struct Retired(Vec<Entity>);
    let mut app = settling(Vec3::ZERO);
    let map = crate::map::tests::construction_fixture_manifest();
    let floor = map.play_area.floor_m();
    app.insert_resource(map)
        .init_resource::<crate::ShotClock>()
        .init_resource::<Record>()
        .init_resource::<Retired>()
        .add_observer(|retired: On<RetirePiece>, mut log: ResMut<Retired>| {
            log.0.push(retired.entity);
        });
    app.update();
    let mut crushed = |chunk: u16, at: Vec3| {
        let body = piece(&mut app, at);
        app.world_mut().entity_mut(body).insert((
            Piece {
                construction: 0,
                chunks: vec![chunk],
                born: 0,
                retired: None,
            },
            yielding(1.0, 1.0),
        ));
        body
    };
    let lying = Vec3::new(3.0, floor + 1.0, 0.0);
    let bodies = [crushed(0, Vec3::Y * (floor - 1.0)), crushed(1, lying)];
    app.update();
    app.update();
    let mut retired = app.world().resource::<Retired>().0.clone();
    retired.sort_unstable();
    let mut both = bodies.to_vec();
    both.sort_unstable();
    assert_eq!(retired, both);
    let recorded: Vec<Event> = (app.world().resource::<Record>().entries.iter())
        .map(|&Entry { event, .. }| event)
        .collect();
    assert_eq!(recorded.len(), 2, "{recorded:?}");
    let lay = Lay::of(lying, Quat::IDENTITY);
    for event in [Event::Dust(0), Event::Crushed(1, lay)] {
        assert!(recorded.contains(&event), "{event:?} in {recorded:?}");
    }
}

/// WHAT RESTS ON A CRUSHED CHUNK WAKES AND FALLS: it is no obstacle any more, to a sleeping body
/// either. Mutant: a crushed chunk disabled in place of leaving.
#[test]
fn what_sleeps_on_a_crushed_chunk_wakes_and_falls() {
    let mut app = settling(Vec3::NEG_Y * GRAVITY);
    slab(&mut app, 1.0 - SIDE);
    let under = piece(&mut app, Vec3::Y * (1.0 - SIDE / 2.0));
    let resting = other_body(&mut app, Vec3::Y * 1.25);
    until_asleep(&mut app, resting);
    app.world_mut().entity_mut(under).insert(yielding(1.0, 1.0));
    wakes_and_falls(&mut app, resting);
}

/// IN THE SHIPPED GAME A BODY ON SEVERAL LOOSE CHUNKS THAT CANNOT CARRY IT BETWEEN THEM COMES DOWN: a
/// tank does not hang on loose bricks. Fixture: two slabs under one beam of twice [`HEAVY`], on the
/// game's own composition. Mutant: this module's plugin left out of the game's.
#[test]
fn a_body_too_heavy_for_the_chunks_under_it_comes_down_in_the_shipped_game() {
    use crate::headless_test::{booted_driving_grid, driving_plane, start_fixed_clock};
    /// Fixture: between the two slabs' middles, m, and no shipped instance's map ordinals.
    const APART: f32 = 2.5;
    const ORDINALS: [u16; 2] = [60_000, 60_001];
    let mut app = booted_driving_grid(driving_plane(0.0));
    start_fixed_clock(&mut app);
    app.update();
    let kind = column();
    for (ordinal, side) in ORDINALS.into_iter().zip([-0.5, 0.5]) {
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, app.world());
        let placed = crate::construction::spawn(
            &mut commands,
            &kind,
            crate::scatter::MapInstance {
                id: format!("press_fixture_{ordinal}"),
                ordinal,
            },
            Isometry3d::from_translation(AT + Vec3::new(10.0, 0.0, side * 10.0)),
            Site::Level,
        );
        queue.apply(app.world_mut());
        let at = AT + Vec3::Z * side * APART;
        lay_slab(&mut app, &kind, placed, at, RigidBody::Static);
    }
    let beam = Vec3::new(0.2, 0.2, 2.0 * APART);
    let at = AT + Vec3::Y * (TOP + beam.y / 2.0);
    let heavy = block(&mut app, RigidBody::Dynamic, at, beam, 2.0 * HEAVY);
    for _ in 0..crate::sim_tick::seconds(2) {
        app.update();
    }
    let height = app.world().get::<Position>(heavy).unwrap().0.y;
    assert!(height < RAISED, "it stands {height} m high");
}
