use std::sync::Arc;

use bevy::math::{DVec3, Vec3};

use super::*;
use crate::construction::ConstructionKind;
use crate::construction::fracture::parts::Gravity;
use crate::construction::tests::wall_construction;

/// Fixture: a brick wall fixture standing intact under its own weight.
struct Wall {
    kind: Arc<ConstructionKind>,
    state: State,
    preload: Vec<f64>,
    work: Vec<f64>,
}

impl Wall {
    fn new(size: Vec3, cells: [usize; 3]) -> Self {
        // The gravity solve runs its parts on the compute pool.
        bevy::tasks::ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let kind = wall_construction(size, cells, "Brick");
        let state = State::new(&kind.structure);
        let preload = Gravity::default()
            .get(&kind.structure, &state, &kind.equilibrium)
            .to_vec();
        Self {
            work: vec![0.0; kind.structure.chunks.len()],
            kind,
            state,
            preload,
        }
    }

    fn standing(&self) -> Standing<'_> {
        Standing {
            structure: &self.kind.structure,
            state: &self.state,
            shapes: &self.kind.layout.blocks,
            preload: &self.preload,
            work: &self.work,
        }
    }

    /// The cells whose centroids lie inside the box `lo..hi`, ordered.
    fn within(&self, lo: Vec3, hi: Vec3) -> Vec<usize> {
        (0..self.kind.structure.chunks.len())
            .filter(|&c| {
                let at = self.kind.structure.chunks[c].centroid;
                at.cmpge(lo).all() && at.cmple(hi).all()
            })
            .collect()
    }
}

/// Fixture: a wall 4 m long and 2.4 m high, and a patch of its face 1 m wide and 0.8 m high.
const WALL: Vec3 = Vec3::new(4.0, 2.4, 0.25);
const PATCH: (Vec3, Vec3) = (Vec3::new(-0.5, 0.8, -1.0), Vec3::new(0.5, 1.6, 1.0));
const THROUGH: DVec3 = DVec3::Z;

fn close(a: f64, b: f64, share: f64) -> bool {
    (a - b).abs() <= share * a.abs().max(b.abs())
}

/// Invariant: the price of pushing a patch of wall out is its boundary's, whatever the cut
/// inside it, so a wall is no stronger the finer it is baked. Relied on by every body's bound
/// (`breakage::bounded`). Every term is a sum over the same boundary: areas, and the gravity
/// preload those areas carry. Mutant: each
/// pressed cell's own joints summed (the fine cut prices several times the coarse).
#[test]
fn joints_between_cells_pressed_together_carry_nothing() {
    let prices: Vec<Price> = [[16, 12, 1], [32, 24, 1]]
        .into_iter()
        .map(|cells| {
            let wall = Wall::new(WALL, cells);
            let pressed = wall.within(PATCH.0, PATCH.1);
            assert_eq!(pressed.len(), cells[0] / 4 * (cells[1] / 3));
            let standing = wall.standing();
            let scratch = &mut Scratch::default();
            let price = standing.shear_out(&pressed, THROUGH, scratch).unwrap();
            let leaves = scratch.leaves(Way::ShearOut);
            assert_eq!(leaves, pressed, "a single leaf has nothing behind");
            price
        })
        .collect();
    assert!(
        close(prices[0].force, prices[1].force, 1e-6)
            && close(prices[0].work, prices[1].work, 1e-6),
        "two cuts, one price: {prices:?}"
    );
}

/// Invariant: a cell with wall behind it leaves with that wall through the free face beyond,
/// whichever face the push enters by, so two leaves bonded together price as one wall of their
/// thickness; and the cells that leave come ordered however the walk met them. Relied on by a
/// body meeting a wall more than one cell thick, and by `breakage::bounded::cut`, which searches
/// the cells. Mutants: the front layer priced alone (about half); a joint read from one side
/// only (from the other face nothing is behind); the cells in the walk's order.
#[test]
fn a_backed_block_leaves_through_the_free_face_behind_it() {
    let thick = WALL.with_z(0.5);
    let price = |layers: usize| {
        let wall = Wall::new(thick, [16, 12, layers]);
        let layer = 0.5 / layers as f32;
        // The layer at each side of the thickness, and the push that enters by it.
        let front = wall.within(PATCH.0, PATCH.1.with_z(layer - 0.25));
        let back = wall.within(PATCH.0.with_z(0.25 - layer), PATCH.1);
        let standing = wall.standing();
        let scratch = &mut Scratch::default();
        let price = standing.shear_out(&front, THROUGH, scratch).unwrap();
        let leaves = scratch.leaves(Way::ShearOut).to_vec();
        standing.shear_out(&back, -THROUGH, scratch).unwrap();
        let returned = scratch.leaves(Way::ShearOut);
        assert_eq!(leaves.len(), front.len() * layers);
        assert!(leaves.is_sorted() && leaves == returned);
        price
    };
    let (two, one) = (price(2), price(1));
    assert!(
        // One boundary summed in two orders.
        close(two.force, one.force, 1e-6) && close(two.work, one.work, 1e-6),
        "two layers price as one: {two:?} against {one:?}"
    );
}

/// Invariant: a cell returns a belt its strength for no longer than the belt takes to do the work
/// its bonds have left, so what a fast belt loses to it is `W / v` whatever the step, what a slow
/// one loses is `F dt`, and work already taken is not returned again. Relied on by the
/// tick-rate independence of a ram. Mutants: `F dt` alone (the fast body's loss halves with the
/// step); the work taken ignored (worked bonds return a fast body the whole `W / v`). Fixture
/// price and speeds.
#[test]
fn a_cell_returns_its_strength_for_no_longer_than_its_give() {
    let price = Price {
        force: 36_000.0,
        work: 400.0,
    };
    let give = price.work / price.force;
    let (dt, fast, slow) = (crate::sim_tick::SIM_STEP.timestep.as_secs_f64(), 10.0, 0.1);
    assert!(fast * dt / 2.0 > give && slow * dt < give);
    for step in [dt, dt / 2.0] {
        assert!(close(
            reaction(price, 0.0, fast, step),
            price.work / fast,
            1e-12
        ));
        assert!(close(
            reaction(price, 0.0, slow, step),
            price.force * step,
            1e-12
        ));
        assert_eq!(reaction(price, 0.0, 0.0, step), price.force * step);
    }
    assert!(close(
        reaction(price, 0.75 * price.work, fast, dt),
        0.25 * price.work / fast,
        1e-12
    ));
    // Spent bonds return a closing body nothing, and hold one that is not closing.
    assert_eq!(reaction(price, 2.0 * price.work, slow, dt), 0.0);
    assert_eq!(reaction(price, price.work, 0.0, dt), price.force * dt);
}

/// Invariant: a leaf pressed along its own length sheds the cells pressed, through its face, at
/// a price that is theirs alone: no dearer for the wall that stands behind them along the push.
/// Relied on by a body, or a piece a body pins, meeting a wall end-on (`breakage::bounded`).
/// Mutants: the plug behind the cells priced (the longer wall dearer), or the cells shed along
/// the wall (more than the pressed leave). Fixture: two walls, one twice the other's length.
#[test]
fn a_leaf_pressed_along_its_length_sheds_the_pressed_cells_through_its_face() {
    let end_on = DVec3::X;
    let shed = |length: f32, cells: usize| {
        let wall = Wall::new(WALL.with_x(length), [cells, 12, 1]);
        let pressed = wall.within(
            Vec3::new(-length / 2.0, 0.8, -1.0),
            Vec3::new(-length / 2.0 + 0.25, 1.6, 1.0),
        );
        assert_eq!(pressed.len(), 4, "the end column's middle cells");
        let standing = wall.standing();
        let scratch = &mut Scratch::default();
        let through = standing.shear_out(&pressed, end_on, scratch).unwrap();
        let plug = scratch.leaves(Way::ShearOut);
        assert_eq!(plug.len(), pressed.len() * cells, "their courses back them");
        let price = standing.shed(&pressed, end_on, scratch).unwrap();
        let leaves = scratch.leaves(Way::Shed);
        assert_eq!(leaves, pressed);
        assert!(price.force < through.force, "{price:?} against {through:?}");
        price
    };
    let (short, long) = (shed(4.0, 16), shed(8.0, 32));
    assert!(
        close(short.force, long.force, 1e-6) && close(short.work, long.work, 1e-6),
        "one price whatever stands behind: {short:?} against {long:?}"
    );
}

/// Invariant: a push that runs into the ground shears nothing out; the cells it presses can
/// only slide off sideways, and the joint the push closes holds them by its friction under the
/// push itself, so they return at least what their joints hold over `1 − μ` (Coulomb; `μ` is
/// the substance pair's). A face slid along is not bounded. Relied on by rubble and a hull
/// borne on a wall, and by a hull grazing one. Mutants: the ground treated as a free face (the
/// wall top prices at its seams), the closed joint carrying nothing (the top is shed at its
/// head joints' price).
#[test]
fn a_push_into_the_ground_sheds_sideways_against_its_own_friction() {
    let wall = Wall::new(WALL, [16, 12, 1]);
    let top = wall.within(Vec3::new(-0.5, 2.2, -1.0), Vec3::new(0.5, 2.4, 1.0));
    let down = Push {
        along: DVec3::NEG_Y,
        closing: 0.0,
        lean: 1.0,
    };
    let material = wall.kind.structure.chunks[0].material;
    let friction = f64::from(crate::substances::pair_friction(
        material.friction,
        material.friction,
    ));
    assert!(friction < 1.0, "fixture: the pair slides");
    let standing = wall.standing();
    let scratch = &mut Scratch::default();
    let given = {
        assert_eq!(standing.shear_out(&top, down.along, scratch), None);
        let along_the_face = Push {
            along: DVec3::X,
            closing: 5.0,
            lean: 0.0,
        };
        assert_eq!(standing.give_along(&top, along_the_face, scratch), None);
        standing.give_along(&top, down, scratch).unwrap()
    };
    assert_eq!((given.way, &given.leaves), (Way::Shed, &top));
    // What slides when the cells leave through either face, from the fixture's geometry: the
    // bed joint under them and the head joint at each end, each at its cohesion at least.
    let cell = WALL / Vec3::new(16.0, 12.0, 1.0);
    let sliding = f64::from((PATCH.1.x - PATCH.0.x) * WALL.z + 2.0 * cell.y * WALL.z);
    let cohesion = (wall.kind.structure.joints.iter())
        .find_map(|joint| joint.seam())
        .map(|seam| f64::from(seam.shear.cohesion))
        .unwrap();
    let beside = cohesion * sliding;
    assert!(
        given.price.force * (1.0 - friction) >= beside * (1.0 - 1e-6),
        "{:?} against the joints beside alone, {beside} N, at friction {friction}",
        given.price
    );
}

/// Invariant: a push shears out the matter behind the cells it presses unless that matter meets
/// the ground or buried matter along it, and only along it. Relied on by a body pressing a
/// wall's foot, and by rubble lying against a half-buried one (`breakage::bounded`). Mutants: a
/// buried cell taken into the plug (the buried end leaves with its courses); a cell already in
/// the plug read as the ground (cells pressed one behind the other shear nothing out); the
/// ground, or buried matter, read before the push's direction (a bottom cell cannot be pushed
/// through its leaf, nor the column beside a buried one). Fixture: the wall's far end column
/// buried.
#[test]
fn a_plug_is_grounded_only_by_what_is_behind_it() {
    let wall = Wall::new(WALL.with_z(0.5), [16, 12, 2]);
    let scratch = &mut Scratch::default();
    let both_layers = wall.within(PATCH.0, PATCH.1);
    wall.standing()
        .shear_out(&both_layers, THROUGH, scratch)
        .unwrap();
    let leaves = scratch.leaves(Way::ShearOut);
    assert_eq!(leaves, both_layers);
    let foot = wall.within(Vec3::new(-0.25, 0.0, -1.0), Vec3::new(0.0, 0.2, 0.0));
    assert_eq!(
        foot.len(),
        1,
        "one bottom cell of the layer the push enters by"
    );
    wall.standing().shear_out(&foot, THROUGH, scratch).unwrap();
    let leaves = scratch.leaves(Way::ShearOut);
    assert_eq!(leaves.len(), 2, "it and the cell behind it");

    let buried: Vec<bool> = (wall.kind.structure.chunks.iter())
        .map(|chunk| chunk.centroid.x > 1.75)
        .collect();
    let buried = wall.kind.structure.buried(&buried);
    let standing = Standing {
        structure: &buried,
        ..wall.standing()
    };
    let end = wall.within(Vec3::new(-2.0, 0.8, -1.0), Vec3::new(-1.75, 1.6, 1.0));
    assert_eq!(standing.shear_out(&end, DVec3::X, scratch), None);
    // The column beside the buried one slides along it.
    let beside = wall.within(Vec3::new(1.5, 0.8, -1.0), Vec3::new(1.75, 1.6, 1.0));
    standing.shear_out(&beside, THROUGH, scratch).unwrap();
    let leaves = scratch.leaves(Way::ShearOut);
    assert_eq!(leaves, beside);
}

/// Invariant: a price does not depend on the pricings before it, a grounded one included,
/// whose walk ends early. Relied on by `breakage::bounded`, which reuses scratch across ticks
/// and differently sized owners. Mutant: a grounded walk's marks left set (the next plug reads
/// those cells as its own and skips their boundary joints).
#[test]
fn a_price_does_not_depend_on_the_pricings_before_it() {
    let scratch = &mut Scratch::default();
    // Fixture: reuse across owners of shrinking and growing sizes, including grounded walks.
    for cells in [[16, 12, 1], [4, 3, 1], [16, 12, 2], [8, 6, 1]] {
        let wall = Wall::new(WALL, cells);
        let standing = wall.standing();
        let patch = wall.within(PATCH.0, PATCH.1);
        let top = wall.within(Vec3::new(-0.5, 1.6, -1.0), Vec3::new(0.5, 2.4, 1.0));
        let alone = standing.shear_out(&patch, THROUGH, &mut Scratch::default());
        assert_eq!(standing.shear_out(&top, DVec3::NEG_Y, scratch), None);
        let reused = standing.shear_out(&patch, THROUGH, scratch);
        assert_eq!(reused, alone);
        assert!(alone.is_some());
    }
}

/// Invariant: a price reads the joints' cracks and the cells' fates as they stand at the pricing,
/// whatever was priced before on the same structure and scratch: a cracked joint holds by
/// friction alone and spends no seam energy, and a joint to a cell that left presses nothing.
/// Relied on by `breakage::bounded`, which prices an owner tick after tick while its laws crack
/// joints and free cells. Mutants: a joint's strengths read the other way round (the cracked
/// boundary holds); seam energy spent on a cracked joint (it takes work); the cell across read
/// as standing whatever its fate (the departed cell leaves again). Fixture: no preload, so a
/// cracked joint's friction holds nothing.
#[test]
fn a_price_follows_the_cracks_and_fates_of_its_tick() {
    let mut wall = Wall::new(WALL.with_z(0.5), [16, 12, 2]);
    wall.preload.fill(0.0);
    let scratch = &mut Scratch::default();
    let patch = wall.within(PATCH.0, PATCH.1);
    let price = |wall: &Wall, scratch: &mut Scratch| {
        wall.standing().shear_out(&patch, THROUGH, scratch).unwrap()
    };
    let intact = price(&wall, scratch);
    assert!(intact.force > 0.0 && intact.work > 0.0, "{intact:?}");
    wall.state.cracked.fill(true);
    let nothing = Price {
        force: 0.0,
        work: 0.0,
    };
    assert_eq!(price(&wall, scratch), nothing);
    wall.state.cracked.fill(false);
    assert_eq!(price(&wall, scratch), intact);

    let front = wall.within(Vec3::new(-0.25, 0.8, -1.0), Vec3::new(0.0, 1.0, 0.0));
    assert_eq!(front.len(), 1, "one cell of the layer the push enters by");
    wall.standing().shear_out(&front, THROUGH, scratch).unwrap();
    let leaves = scratch.leaves(Way::ShearOut);
    assert_eq!(leaves.len(), 2, "the cell and the one behind it");
    let behind = *(leaves.iter())
        .find(|cell| !front.contains(cell))
        .expect("one cell is pressed, so one of the two is behind it");
    wall.state.fate[behind] = crate::construction::fracture::Fate::Fallen;
    wall.standing().shear_out(&front, THROUGH, scratch).unwrap();
    let leaves = scratch.leaves(Way::ShearOut);
    assert_eq!(leaves, front);
}

/// Invariant: a shed returns the cells of the side whose price it returns, whichever side it
/// walked last. Relied on by `breakage::bounded`, which frees the cells a give names at that
/// give's price. Mutants: the cells of the last side walked kept as the least; the last plug
/// walked returned. Fixture: a wall two cells long and eight thick, pushed down on a top cell
/// of each end column at two places mirrored across the thickness: whichever side holds least,
/// it is not the side walked last at every cell. The four sides move four different counts of
/// cells and take four different works.
#[test]
fn a_shed_returns_the_cells_of_the_side_it_prices() {
    let wall = Wall::new(Vec3::new(0.5, 2.4, 2.0), [2, 12, 8]);
    let standing = wall.standing();
    let scratch = &mut Scratch::default();
    // Per column along the length and per place across the thickness: the cells from the
    // pressed one to the wall's face on each side, itself included.
    for (x, [left, right]) in [(-0.125, [1, 2]), (0.125, [2, 1])] {
        for (z, [near, far]) in [(-0.375, [3, 6]), (0.375, [6, 3])] {
            let at = Vec3::new(x, 2.3, z);
            let top = wall.within(at - 0.05, at + 0.05);
            assert_eq!(top.len(), 1, "one top cell");
            let sides = [
                (DVec3::NEG_X, left),
                (DVec3::X, right),
                (DVec3::NEG_Z, near),
                (DVec3::Z, far),
            ]
            .map(|(side, count)| {
                let (price, ..) = (standing.parting(&top, side, Some(DVec3::NEG_Y), scratch))
                    .expect("every side is a free face");
                assert_eq!(scratch.cells.len(), count, "toward {side}");
                (price.work, scratch.cells.clone())
            });
            for (i, (work, _)) in sides.iter().enumerate() {
                assert!(
                    (sides[..i].iter()).all(|(other, _)| !close(*work, *other, 1e-6)),
                    "fixture: each side takes its own work, {sides:?}"
                );
            }
            let price = standing.shed(&top, DVec3::NEG_Y, scratch).unwrap();
            let leaves = scratch.leaves(Way::Shed);
            let of: Vec<_> = (sides.iter()).filter(|(_, plug)| *plug == leaves).collect();
            let &[(work, _)] = &of[..] else {
                panic!("{leaves:?} is the plug of one side of {sides:?}");
            };
            assert!(
                // Not to the bit: the shed's side directions come from the cells' f32 planes,
                // these are exact axes.
                close(price.work, *work, 1e-6),
                "{price:?} with the cells of a side that takes {work} J"
            );
        }
    }
}

/// Invariant: selecting shear-out keeps its own plug after pricing an open sideways way.
/// `breakage::bounded` frees those cells at the selected price. Mutants: return the shed's
/// cells for shear-out, or let the sideways walks overwrite the shear-out plug.
#[test]
fn a_winning_shear_out_keeps_its_own_cells_after_pricing_shed() {
    // Fixture: a thin leaf pushed through its face; sideways walks take longer plugs.
    let wall = Wall::new(WALL, [16, 12, 1]);
    let pressed = wall.within(PATCH.0, PATCH.1);
    let standing = wall.standing();
    let scratch = &mut Scratch::default();
    let push = Push {
        along: THROUGH,
        closing: 0.0,
        lean: 1.0,
    };
    let ways: Vec<_> = standing.ways(&pressed, push, scratch).collect();
    let [(Way::ShearOut, through), (Way::Shed, shed)] = ways.as_slice() else {
        panic!("fixture: both ways are open, {ways:?}");
    };
    assert!(
        through.force < shed.force,
        "fixture: shear-out wins, {ways:?}"
    );
    let leaves = scratch.leaves(Way::ShearOut).to_vec();
    assert_eq!(leaves, pressed, "the through plug is the pressed patch");
    assert_ne!(leaves, scratch.leaves(Way::Shed), "fixture: distinct plugs");
    let given = standing.give_along(&pressed, push, scratch).unwrap();
    assert_eq!(given.way, Way::ShearOut);
    assert_eq!(given.price, *through);
    assert_eq!(given.leaves, leaves);
}
