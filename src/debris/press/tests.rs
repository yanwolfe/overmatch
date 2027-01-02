//! The press on a lone chunk, in the game's building-destruction model (game state only), on the
//! authority's shipped plugins and Avian's own contacts. Fixture throughout: a brick slab across
//! two rests, clear of the placed construction it is a chunk of, and blocks standing on its middle.

use std::sync::Arc;

use super::*;
use crate::construction::ConstructionKind;
use crate::construction::breakage::tests::{composed_kind, seamed};
use crate::construction::breakage::{
    Entry, Event, LOOSE_GAP_M, Lay, Record, RetirePiece, Site, launch, piece_layers, spawn_piece,
};
use crate::construction::fracture::Seam;
use crate::construction::schema::{Bond, SurfaceFrame};
use crate::construction::tests::{Column, STRONG_MORTAR};
use crate::track::oracle::{BlockField, TerrainBlock};
use crate::track::terrain::{FieldSurface, TrackField};
use avian3d::prelude::*;
use bevy::ecs::system::RunSystemOnce;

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
/// its own weight's `W L / 8` over [`STRONG_MORTAR`]'s bending strength): one far under it, one past
/// it and far under what its rubble bears ([`rubble`]).
const HELD: f32 = 200.0;
const CRACKING: f32 = 3000.0;
/// Fixture: the slab is the column's middle length.
const SLAB: u16 = 1;
/// Fixture: where the slab lies, clear of the placed construction at the origin.
const AT: Vec3 = Vec3::new(50.0, 0.0, 0.0);

/// Fixture: the ground under it, its middle and its sides, m.
const UNDER: Vec3 = Vec3::new(AT.x, -0.5, AT.z);
const GROUND: Vec3 = Vec3::new(8.0, 1.0, 8.0);

/// The ground as belts and rubble read it.
pub(crate) fn ground() -> TrackField {
    let ground = TerrainBlock::new(UNDER, Quat::IDENTITY, GROUND);
    TrackField {
        revision: None,
        field: Some(BlockField::new(vec![ground])),
    }
}

/// The brick column the slab is a length of, as strong as [`STRONG_MORTAR`]: the slab spans its rests.
fn column() -> Arc<ConstructionKind> {
    column_of(STRONG_MORTAR)
}

/// [`column`], laid in `mortar`.
fn column_of(mortar: Seam) -> Arc<ConstructionKind> {
    let column = Column {
        base: 0.0,
        attachment: "mortared",
        substance: "Brick",
        frame: SurfaceFrame::Upright,
        bond: Bond::Seam,
        width: WIDE,
        length: THICK,
        taper: 0.0,
    };
    seamed(&column.kind(), mortar)
}

/// Lays the slab of the column `placed`, of kind `kind`, at `at` across two rests that are bodies of
/// type `rests`: static ones are ground ([`block`]).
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

/// What the rubble of `slab` bears over its bed, N: its row's pressure on the slab's two sides.
fn rubble(app: &App, slab: Entity) -> f32 {
    let breakage = app.world().get::<Breakage>(slab).unwrap();
    let units = breakage.live.structure.chunks[usize::from(SLAB)]
        .material
        .units;
    units.expect("brick states its units").rubble.bears * WIDE * WIDE
}

/// Fixture: the mass, kg, of a press half as heavy again as what the rubble of `slab` bears.
fn crushing(app: &App, slab: Entity) -> f32 {
    1.5 * rubble(app, slab) / GRAVITY
}

struct Rig {
    app: App,
    slab: Entity,
}

impl Rig {
    /// The slab across two rests that are bodies of type `rests` on fixed ground.
    fn new(rests: RigidBody) -> Self {
        Self::of(&column(), rests)
    }

    /// [`Self::new`], its slab a length of the column `kind`.
    fn of(kind: &Arc<ConstructionKind>, rests: RigidBody) -> Self {
        let (mut app, placed) = composed_kind(false, kind);
        sim_plugin(&mut app);
        app.insert_resource(Gravity(Vec3::NEG_Y * GRAVITY))
            .insert_resource(ground());
        app.update(); // Bevy's first update has zero delta: no step.
        let ground = block(&mut app, RigidBody::Static, UNDER, GROUND, 1.0);
        app.world_mut().entity_mut(ground).insert(FieldSurface);
        let slab = lay_slab(&mut app, kind, placed, AT, rests);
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
        let lay = self.lay();
        let rubble = breakage.crush(usize::from(SLAB), Lay::of(lay.translation, lay.rotation));
        let price = price(sections, &material, &rubble);
        (self.app.world_mut().entity_mut(self.slab)).insert(yielding(price, 0.0));
    }

    /// The most the slab returns its presses over the next step, N·s.
    fn most(&self) -> f32 {
        let yielding = self.yielding().expect("the slab yields");
        (yielding.most).expect("a block that stands on it asks it for more than it holds")
    }

    /// Whether the slab's own weight asks a section for all it holds, its presses apart.
    fn overloads_itself(&mut self) -> bool {
        let slab = self.slab;
        let reads =
            move |transfers: Res<ContactTransfers>, others: Others, pieces: Query<&Breakage>| {
                let breakage = pieces.get(slab).expect("the slab stands");
                let (block, sections) = breakage.sections(usize::from(SLAB)).unwrap();
                let material = &breakage.live.structure.chunks[usize::from(SLAB)].material;
                let groups = transfers.touching(slab);
                let met = Met::of(groups, breakage.origin, transfers.dt(), &others);
                let (with, without) = (met.contacts(true), met.contacts(false));
                (sections.share(block, material, Vec3::ZERO.as_dvec3(), &with, &without)).is_none()
            };
        (self.app.world_mut().run_system_once(reads)).expect("its parameters are there")
    }

    fn crushed(&self) -> Vec<Lay> {
        (self.app.world().resource::<Record>().entries.iter())
            .filter_map(|entry| match entry.event {
                Event::Crushed(SLAB, lay, _) => Some(lay),
                _ => None,
            })
            .collect()
    }
}

/// A cuboid of `mass` kg that is no piece: loose, or ground where its body is static.
fn block(app: &mut App, body: RigidBody, at: Vec3, size: Vec3, mass: f32) -> Entity {
    let layers = if body.is_static() {
        CollisionLayers::new([Layer::Terrain], LayerMask::ALL)
    } else {
        piece_layers()
    };
    app.world_mut()
        .spawn((
            body,
            Position(at),
            Rotation::default(),
            Collider::cuboid(size.x, size.y, size.z),
            ColliderDensity(mass / (size.x * size.y * size.z)),
            layers,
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

/// An authority whose record holds two slabs of the column it returns, crushed one after the other, the
/// second's rubble rising over the edge of the first's.
pub(crate) fn two_crushed() -> (Arc<ConstructionKind>, App) {
    /// Fixture: between the slabs' middles, m.
    const APART: f32 = 2.5;
    let kind = column();
    let mut rig = Rig::new(RigidBody::Static);
    for aside in [Vec3::ZERO, Vec3::X * APART] {
        if aside != Vec3::ZERO {
            let world = rig.app.world_mut();
            let placed = (world.query_filtered::<Entity, (With<Breakage>, Without<Piece>)>())
                .single(world)
                .expect("the fixture places one construction");
            rig.slab = lay_slab(&mut rig.app, &kind, placed, AT + aside, RigidBody::Static);
        }
        let mass = crushing(&rig.app, rig.slab);
        let heavy = rig.place(RigidBody::Dynamic, aside, BLOCK, mass);
        for _ in 0..crate::sim_tick::seconds(2) {
            rig.app.update();
        }
        assert!(!rig.stands(), "the press crushed the slab within 2 s");
        rig.app.world_mut().despawn(heavy);
    }
    assert_eq!(rig.crushed().len(), 2);
    (kind, rig.app)
}

/// A CHUNK ASKED FOR MORE THAN IT HOLDS GIVES UNTIL IT LEAVES, ONCE, WHERE IT LAY. In every step
/// after it turns it returns its press no more than it carries, so the press never gains upward
/// speed, in the step it leaves neither; and it is no obstacle after. What a tank standing on loose
/// matter relies on, and the drawn units on the lay. Mutants: the bound on the presses dropped, or
/// not renewed after its first step; the lay read before the body moved to it.
#[test]
fn an_overloaded_chunk_gives_under_its_press_until_it_leaves() {
    let mut rig = Rig::new(RigidBody::Static);
    let mass = crushing(&rig.app, rig.slab);
    let heavy = rig.press(0.0, mass, 0.0);
    let mut gave = 0;
    let mut lay = Transform::IDENTITY;
    for _ in 0..crate::sim_tick::seconds(1) {
        let most = rig.yielding().is_some().then(|| rig.most());
        lay = rig.lay();
        let fell = rig.fall(heavy);
        let returned = rig.step(heavy, mass);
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

/// THE BOUND OUTLASTS A STEP THAT READS NO PRESS. A track rolling over rubble leaves a chunk and
/// comes down on it again, and a chunk unbounded after each such step would push the tank back up
/// out of it. Fixture: the block lifted by its own height for one step and set back at rest where
/// it stood. Mutant: the bound cleared in a step that gives no reading.
#[test]
fn a_step_that_reads_no_press_keeps_the_bound() {
    let mut rig = Rig::new(RigidBody::Static);
    let mass = crushing(&rig.app, rig.slab);
    let heavy = rig.press(0.0, mass, 0.0);
    rig.turn();
    let most = rig.most();
    assert!(
        mass * GRAVITY * DT > most * 1.001,
        "fixture: the slab lets the block in"
    );
    let stood = *rig.app.world().get::<Position>(heavy).unwrap();
    let set = |rig: &mut Rig, at: Position| {
        let mut heavy = rig.app.world_mut().entity_mut(heavy);
        heavy.insert((at, LinearVelocity::ZERO, AngularVelocity::ZERO));
    };
    set(&mut rig, Position(stood.0 + Vec3::Y * BLOCK.y));
    let returned = rig.step(heavy, mass);
    assert!(
        returned.abs() < most * 1e-3,
        "fixture: nothing holds the lifted block"
    );
    set(&mut rig, stood);
    let returned = rig.step(heavy, mass);
    assert!(returned <= most * 1.001, "{returned} N·s past {most}");
}

/// A CRACKED CHUNK BEARS WHAT ITS OWN RUBBLE WOULD: breaking matter makes it no weaker than what it
/// breaks into. A body that cracks it and weighs less comes to rest on it, and neither that nor a
/// blow the chunk stops takes anything from it. A fallen house relies on it to lie in pieces under its
/// own weight. Mutants: the bound read from its sections alone; every step's work counted.
#[test]
fn a_cracked_chunk_bears_what_its_rubble_would() {
    let mut rig = Rig::new(RigidBody::Static);
    let press = rig.press(0.0, CRACKING, 0.0);
    rig.turn();
    let stood = rig.height(press);
    for _ in 0..8 {
        rig.app.update();
    }
    let bears = rubble(&rig.app, rig.slab) * DT;
    let most = rig.most();
    assert!((most / bears - 1.0).abs() < 0.01, "{most} N·s of {bears}");
    // DERIVED: stopping it takes a tenth of what the slab has left over its weight.
    let spare = bears - CRACKING * GRAVITY * DT;
    rig.push(press, 0.1 * spare / CRACKING);
    for _ in 0..4 {
        rig.app.update();
    }
    assert_eq!(rig.yielding().expect("it stands").taken, 0.0);
    assert!(rig.fall(press).abs() < 0.02, "the slab holds the press");
    let sunk = stood - rig.height(press);
    assert!(sunk < 0.005, "the press sank {sunk} m into the slab");
}

/// A CHUNK THAT CANNOT EVEN CARRY ITSELF GIVES AND BEARS LIKE ANY OTHER: no share of a press leaves
/// its sections what they hold, which is no reason to stand rigid under one; a third to over half
/// of the chunks a fall or a tank crushes are such (MEASURED, a town house). Fixture: a mortar of
/// 0.1 MPa, where the slab's own weight asks 0.2 of its middle (DERIVED, `w L² / 8` over `b h² /
/// 6`, 1.8 m between its rests). Mutant: such a chunk unbounded.
#[test]
fn a_chunk_too_weak_for_its_own_weight_bears_its_rubble_too() {
    const WEAK: Seam = Seam {
        tensile: 0.1e6,
        bending: 0.1e6,
        ..STRONG_MORTAR
    };
    let mut rig = Rig::of(&column_of(WEAK), RigidBody::Static);
    rig.press(0.0, HELD, 0.0);
    rig.turn();
    rig.app.update();
    assert!(rig.overloads_itself(), "fixture: it cannot carry itself");
    let bears = rubble(&rig.app, rig.slab) * DT;
    let most = rig.most();
    assert!((most / bears - 1.0).abs() < 0.01, "{most} N·s of {bears}");
    let mass = crushing(&rig.app, rig.slab);
    rig.press(0.4, mass, 0.0);
    for _ in 0..crate::sim_tick::seconds(1) {
        rig.app.update();
    }
    assert!(
        !rig.stands(),
        "a press past its rubble's bearing crushes it"
    );
}

/// A CHUNK ASLEEP IS BOUNDED IN THE STEP THAT WAKES IT: a heap sleeps until a track comes onto it,
/// and must not stand rigid under its first step. Fixture: the slab asleep under [`HELD`], and most
/// of what its rubble bears set down beside that at 0.5 m/s, which a rigid slab stops at once with
/// about twice its bound. Mutant: a chunk the step wakes named from the next.
#[test]
fn a_press_that_wakes_a_cracked_chunk_meets_its_bound() {
    let mut rig = Rig::new(RigidBody::Static);
    rig.crack();
    rig.press(-0.4, HELD, 0.0);
    for _ in 0..crate::sim_tick::seconds(3) {
        rig.app.update();
    }
    let slab = rig.slab;
    let sleeps = |rig: &Rig| rig.app.world().entity(slab).contains::<Sleeping>();
    assert!(sleeps(&rig), "fixture: the slab sleeps");
    let mass = 0.8 * rubble(&rig.app, slab) / GRAVITY;
    let heavy = rig.press(0.4, mass, 0.5);
    let (returned, most) = (0..4)
        .find_map(|_| {
            let most = rig.most();
            let returned = rig.step(heavy, mass);
            (!sleeps(&rig)).then_some((returned, most))
        })
        .expect("fixture: the press wakes it");
    assert!(returned > 0.1 * most, "fixture: the press lands");
    assert!(returned <= most * 1.001, "{returned} N·s past {most}");
}

/// IT DOES NOT MATTER WHO PRESSES: a vehicle and a piece of the same weight on the same bed crush a
/// chunk in the same step. Mutant: a bound or a work by the presser's kind.
#[test]
fn a_vehicle_and_a_piece_crush_a_chunk_alike() {
    let vehicle = CollisionLayers::new([Layer::Vehicle], LayerMask::ALL);
    let [vehicle, piece] = [vehicle, piece_layers()].map(|layers| {
        let mut rig = Rig::new(RigidBody::Static);
        let mass = crushing(&rig.app, rig.slab);
        let heavy = rig.press(0.0, mass, 0.0);
        rig.app.world_mut().entity_mut(heavy).insert(layers);
        (0..crate::sim_tick::seconds(1))
            .position(|_| {
                rig.app.update();
                !rig.stands()
            })
            .expect("the press does the slab's work within 1 s")
    });
    assert_eq!(vehicle, piece);
}

/// TWO PRESSES HAVE ONE BOUND BETWEEN THEM, AND ALL THEY LOSE TO THE CHUNK IS ITS WORK, ONCE: the slab
/// would hold either, and gives under both until they have crushed it. Mutants: a bound a press; the
/// work of one of them counted.
#[test]
fn two_presses_share_the_bound_and_their_work_is_counted_once() {
    let mut rig = Rig::new(RigidBody::Static);
    rig.crack();
    let mass = crushing(&rig.app, rig.slab) / 2.0;
    assert!(
        mass * GRAVITY < rubble(&rig.app, rig.slab),
        "fixture: the slab holds either"
    );
    let pair = [-0.4, 0.4].map(|z| rig.press(z, mass, 0.0));
    rig.app.update();
    rig.app.update();
    let most = rig.most();
    let taken = rig.yielding().expect("it yields").taken;
    let before = pair.map(|body| rig.fall(body));
    rig.app.update();
    let (mut returned, mut done) = (0.0, 0.0);
    for (body, before) in pair.into_iter().zip(before) {
        let after = rig.fall(body);
        let upward = mass * (before + GRAVITY * DT - after);
        returned += upward;
        // DERIVED: what the contact took of it, its weight's work less the energy it gained.
        done += upward * (before + after) / 2.0;
    }
    assert!(returned <= most * 1.001, "{returned} N·s past {most}");
    let counted = rig.yielding().expect("it stands").taken - taken;
    let share = counted / f64::from(done);
    assert!((share - 1.0).abs() < 0.1, "{counted} J counted of {done}");
    for _ in 0..crate::sim_tick::seconds(1) {
        rig.app.update();
    }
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
    let mass = crushing(&rig.app, rig.slab);
    let beam = rig.place(
        RigidBody::Dynamic,
        Vec3::ZERO,
        Vec3::new(0.2, 0.2, 3.0),
        mass,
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
/// bounded, and its rests stay Avian's rigid contacts, so pieces under a press keep interacting. They
/// give it no more than they give a chunk that passes on the whole press. Mutant: every point on a
/// moving body in the bound.
#[test]
fn a_yielding_chunk_stays_on_the_loose_bodies_it_rests_on() {
    // How deep the slab goes within a second, m, and in how many of its steps it gives.
    let sinks = |gives: bool| {
        let mut rig = Rig::new(RigidBody::Dynamic);
        let mass = crushing(&rig.app, rig.slab);
        rig.press(0.0, mass, 0.0);
        let lay = rig.height(rig.slab);
        let (mut sunk, mut gave) = (0.0_f32, 0);
        for _ in 0..crate::sim_tick::seconds(1) {
            if !gives {
                (rig.app.world_mut().entity_mut(rig.slab)).insert(Strength::Whole);
            }
            gave += usize::from(rig.yielding().is_some());
            rig.app.update();
            sunk = sunk.max(lay - rig.height(rig.slab));
        }
        (sunk, gave)
    };
    let ((sunk, gave), (held, none)) = (sinks(true), sinks(false));
    assert!(gave > 1 && none == 0, "fixture: only the first slab gives");
    assert!(sunk <= held, "the slab sank {sunk} m, {held} m if it holds");
}

/// A BLOW THAT LASTS PART OF A STEP TURNS NOTHING YIELDING, THE CHUNK'S OWN OR ONE PASSED DOWN THROUGH
/// WHAT RESTS ON IT: a lone chunk has no law for a blow yet, and its reading must not invent a press
/// from one. The block's stop moves in one step what [`CRACKING`] presses in one, which turns the slab
/// (`a_cracked_chunk_bears_what_its_rubble_would`). Mutants: the step's whole impulse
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
        rig.push(falling, (CRACKING / HELD - 1.0) * GRAVITY * DT);
        for _ in 0..4 {
            rig.app.update();
            assert!(
                rig.stands() && rig.yielding().is_none(),
                "through {between} blocks"
            );
        }
    }
}

/// A CRUSHED CHUNK LEAVES ONCE, BELOW THE FLOOR TOO: one retirement has both causes, and the floor's
/// comes first, for nobody sees what lies there. Two systems would despawn one piece twice. Fixture:
/// the slab crushed as it lies on the ground, and the floor set over it. Mutants: a retirement a
/// cause; the crushed cause read first.
#[test]
fn a_crushed_chunk_below_the_floor_leaves_once_by_the_floor() {
    #[derive(Resource, Default)]
    struct Retired(Vec<Entity>);
    let mut rig = Rig::new(RigidBody::Static);
    rig.app.init_resource::<Retired>().add_observer(
        |retired: On<RetirePiece>, mut log: ResMut<Retired>| {
            log.0.push(retired.entity);
        },
    );
    rig.app.update();
    rig.app.update();
    rig.app
        .insert_resource(crate::map::tests::fixture_manifest(4096.0, 100.0, 2048.0));
    (rig.app.world_mut().entity_mut(rig.slab)).insert(yielding(1.0, 1.0));
    rig.app.update();
    rig.app.update();
    assert_eq!(rig.app.world().resource::<Retired>().0, [rig.slab]);
    let recorded: Vec<Event> = (rig.app.world().resource::<Record>().entries.iter())
        .map(|&Entry { event, .. }| event)
        .collect();
    assert_eq!(recorded, [Event::Dust(SLAB, [0; 3])]);
}

/// IN THE SHIPPED GAME A BODY ON SEVERAL LOOSE CHUNKS THAT CANNOT CARRY IT BETWEEN THEM COMES DOWN: a
/// tank does not hang on loose bricks. Fixture: two slabs under one beam half as heavy again
/// as their rubble bears, on the game's own composition. Mutant: this module's plugin left out of the game's.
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
    let mut mass = 0.0;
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
        let slab = lay_slab(&mut app, &kind, placed, at, RigidBody::Static);
        mass += crushing(&app, slab);
    }
    let beam = Vec3::new(0.2, 0.2, 2.0 * APART);
    let at = AT + Vec3::Y * (TOP + beam.y / 2.0);
    let heavy = block(&mut app, RigidBody::Dynamic, at, beam, mass);
    for _ in 0..crate::sim_tick::seconds(2) {
        app.update();
    }
    let height = app.world().get::<Position>(heavy).unwrap().0.y;
    assert!(height < RAISED, "it stands {height} m high");
}
