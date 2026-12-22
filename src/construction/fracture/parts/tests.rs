//! Hand-checkable gates for the part-scale verdict of the game's environment destruction model
//! (game state only). Fixture geometry and strengths are labelled fixture data: they select
//! which law term governs, never a shipped value. Each analytical expectation is DERIVED beside it.

use super::*;
use crate::construction::fracture::{Bond, Cause, Chunk, Joint, Material, Origin, Seam, bondsolve};
use crate::construction::tests::compute_pool;
use bevy::math::Vec3;

/// A fixture physics step, s: the simulation owner's tick.
const STEP: f32 = crate::sim_tick::SIM_STEP.dt();

fn g() -> f64 {
    f64::from(crate::physical_laws::gravity_mps2())
}

fn brick() -> Material {
    Material::shipped("Brick", crate::construction::schema::SurfaceFrame::Upright)
}

/// Fixture seam: tensile strength `tensile` Pa, pulled and bent alike, cohesion `cohesion` Pa,
/// the brick's works.
fn seam(tensile: f32, cohesion: f32) -> Seam {
    let mut seam = brick().seam;
    seam.tensile = tensile;
    seam.bending = tensile;
    seam.shear.cohesion = cohesion;
    seam
}

/// A fixture cube chunk of side `side` m centred at `centre`.
fn cube(centre: Vec3, side: f32) -> Chunk {
    let material = brick();
    let volume = side * side * side;
    Chunk {
        volume,
        centroid: centre,
        mass: material.density * volume,
        material,
    }
}

fn joint(a: usize, b: Side, centroid: Vec3, normal: Vec3, area: f32, bond: Bond) -> Joint {
    Joint {
        a,
        b,
        area,
        centroid,
        normal,
        bond,
    }
}

/// The fixture's rows with nothing buried, each element its own component; a fixture the soil
/// holds sites it ([`Structure::sited`]).
fn structure(chunks: Vec<Chunk>, part_of: Vec<usize>, joints: Vec<Joint>) -> Structure {
    let elements = part_of.iter().max().map_or(0, |&e| e + 1);
    Structure::new(
        chunks,
        part_of,
        (0..elements).collect(),
        joints,
        bondsolve::Geometry::CircularFixture,
    )
}

fn press(chunk: usize, at: Vec3, force: Vec3) -> Load {
    Load {
        chunk,
        at,
        energy: 0.0,
        crushed: 0.0,
        blow: Vec3::ZERO,
        press: force,
        peak: None,
        origin: Origin::Field,
    }
}

/// The force part `a` hands across each interface between `a` and `b`, summed over its joints.
fn reaction(assessment: &Assessment, a: usize, b: Option<usize>) -> DVec3 {
    let graph = &assessment.graph;
    let n = graph.parts.len();
    graph
        .interfaces
        .iter()
        .filter(|i| (i.a, i.b) == (a, b) || (Some(i.a), i.b.map(Some)) == (b, Some(Some(a))))
        .flat_map(|i| i.bonded.iter().chain(&i.push))
        .map(|&e| {
            let edge = &graph.edges[e];
            let sign = if edge.a == a { 1.0 } else { -1.0 };
            edge.resultant(&graph.nodes, &assessment.answer[n..]).linear * sign
        })
        .sum()
}

fn close(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= 1e-6 * expected.abs().max(1.0),
        "{what}: {actual} against {expected}"
    );
}

/// `pattern`'s factorization of `edges`, each edge computing its stiffness afresh.
fn refactor_cold(
    pattern: &mut FactorPattern,
    factor: &mut Factor,
    nodes: &[Node],
    edges: &[Edge],
) -> Result<(), Vec<Mechanism>> {
    let joints: Vec<usize> = (0..edges.len()).collect();
    let cold = StiffnessCache::default();
    pattern.refactor(
        factor,
        nodes,
        edges,
        &joints,
        &cold,
        &mut Assembled::default(),
    )
}

/// The factor of `edges`, each edge computing its stiffness afresh.
fn factor_cold(nodes: &[Node], edges: &[Edge]) -> Result<Factor, Box<(Factor, Vec<Mechanism>)>> {
    let joints: Vec<usize> = (0..edges.len()).collect();
    let cold = StiffnessCache::default();
    Factor::new(nodes, edges, &joints, &cold, &mut Assembled::default())
}

/// A LINTEL ON TWO PIERS SHARES ITS LOAD BY THE LEVER OF ITS TWO JOINTS. The piers are buried
/// parts; the lintel is one rigid part on two equal disk joints at x = ±s. DERIVED: vertical
/// equilibrium gives each joint P/2 from the centred weight; a point load P at x = a adds
/// ±P a s / (2 s² + r²/2), the disks' own rocking stiffness (r²/4 each) beside the lever.
/// The pier under the load carries more, and the two shares sum to the load.
#[test]
fn a_lintel_on_two_piers_shares_its_load() {
    let (s, side, area) = (1.0_f32, 0.4_f32, 0.04_f32);
    let bond = Bond::Bonded(seam(1e9, 1e9));
    let chunks = vec![
        cube(Vec3::new(-s, -side / 2.0, 0.0), side),
        cube(Vec3::new(s, -side / 2.0, 0.0), side),
        cube(Vec3::new(0.0, side / 2.0, 0.0), side),
    ];
    let joints = vec![
        joint(
            2,
            Side::Chunk(0),
            Vec3::new(-s, 0.0, 0.0),
            Vec3::Y,
            area,
            bond,
        ),
        joint(
            2,
            Side::Chunk(1),
            Vec3::new(s, 0.0, 0.0),
            Vec3::Y,
            area,
            bond,
        ),
    ];
    let structure = structure(chunks, vec![0, 1, 2], joints).burying(&[true, true, false]);
    let weight = f64::from(structure.chunks[2].mass) * g();
    let (load, at) = (2000.0_f64, 0.5_f64);
    let mut state = State::new(&structure);
    let mut assessment = Assessment::default();
    let (failures, _) = assessment.advance(
        &structure,
        &mut state,
        &[press(
            2,
            Vec3::new(at as f32, side / 2.0, 0.0),
            Vec3::NEG_Y * load as f32,
        )],
        Vec3::ZERO,
        STEP,
        false,
    );
    assert!(failures.is_empty(), "{failures:?}");
    let radius_squared = f64::from(area) / std::f64::consts::PI;
    let s = f64::from(s);
    let moment_share = load * at * s / (2.0 * s * s + radius_squared / 2.0);
    let left = -reaction(&assessment, 2, Some(0)).y;
    let right = -reaction(&assessment, 2, Some(1)).y;
    // The lintel hands its load down: a compressive, downward force on each pier.
    close(left, (weight + load) / 2.0 - moment_share, "left pier");
    close(right, (weight + load) / 2.0 + moment_share, "right pier");
    close(left + right, weight + load, "sum");
}

fn tick(
    structure: &Structure,
    state: &mut State,
    assessment: &mut Assessment,
    loads: &[Load],
) -> Vec<Failure> {
    assessment
        .advance(structure, state, loads, Vec3::ZERO, STEP, false)
        .0
}

/// A CANTILEVER HELD AT ONE INTERFACE CARRIES THE SUM AND MOMENT OF ITS LOADS, AND CRACKS AT ITS
/// NAVIER LIMIT. A beam cube hangs off a buried wall by one vertical disk joint. DERIVED: the
/// joint carries W + P and the moment W d + P L about its centre; a disk's peak tension is
/// 4 M / (r A), so P* = (f_t r A / 4 − W d) / L. Past it the interface cracks (Tension); next
/// tick the cracked face has no compression to hold the moment, tips, and the beam is released.
#[test]
fn a_cantilever_carries_its_load_and_falls_past_its_navier_limit() {
    let (side, area, tensile) = (0.4_f32, 0.04_f32, 1.0e6_f32);
    let chunks = vec![
        cube(Vec3::new(-side / 2.0, 0.0, 0.0), side),
        cube(Vec3::new(side / 2.0, 0.0, 0.0), side),
    ];
    let joints = vec![joint(
        1,
        Side::Chunk(0),
        Vec3::ZERO,
        Vec3::X,
        area,
        Bond::Bonded(seam(tensile, 1e9)),
    )];
    let structure = structure(chunks, vec![0, 1], joints).burying(&[true, false]);
    let weight = f64::from(structure.chunks[1].mass) * g();
    let (d, lever) = (f64::from(side) / 2.0, f64::from(side));
    let radius = (f64::from(area) / std::f64::consts::PI).sqrt();
    let limit = (f64::from(tensile) * radius * f64::from(area) / 4.0 - weight * d) / lever;
    assert!(limit > 0.0, "the fixture beam holds its own weight");
    let tip = |factor: f64| {
        press(
            1,
            Vec3::new(side, 0.0, 0.0),
            Vec3::NEG_Y * (factor * limit) as f32,
        )
    };
    let mut state = State::new(&structure);
    let mut assessment = Assessment::default();
    assert!(tick(&structure, &mut state, &mut assessment, &[tip(0.98)]).is_empty());
    let n = assessment.graph.parts.len();
    let edge = &assessment.graph.edges[0];
    let carried = edge.resultant(&assessment.graph.nodes, &assessment.answer[n..]);
    close(-carried.linear.y, weight + 0.98 * limit, "shear");
    close(
        carried.angular.length(),
        weight * d + 0.98 * limit * lever,
        "moment",
    );
    let failures = tick(&structure, &mut state, &mut assessment, &[tip(1.02)]);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].cause, Cause::Tension);
    assert!(assessment.support.is_empty(), "a cracked face still bears");
    let failures = tick(&structure, &mut state, &mut assessment, &[tip(1.02)]);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].cause, Cause::Tip);
    assert_eq!(assessment.support, vec![vec![1]]);
}

/// A CHAIN OF CHUNKS BENDS AS ITS MEMBER DOES. Shipped wood laid along a cantilever of `n` equal
/// lengths `s`, joined end to end by disk joints of area `A` and held at a ground joint, takes a
/// load `P` across its tip. Each joint's lever is its two centroids' distance to its plane, `s/2`
/// a side, so a hinge's stiffness is `E I / s` (`2 E I / s` at the ground, one side) with `I =
/// A²/4π` and `E` the grain's modulus along the member, and a joint's slip stiffness `A G / s`.
/// DERIVED tip deflection, the hinges' rotations times their arms plus the slips:
/// `P s³/(E I) (n³/3 + n/6) + P s (n − ½)/(A G)`, whose bending is Euler–Bernoulli's
/// `P L³/3EI` times `1 + 1/2n²`. Every kernel's reader relies on it: a hole, a landing and the
/// gravity preload ([`Kernel::hold`]).
/// Mutants: a lever of the equal-volume cube's half side stiffens a slender length's hinges
/// several times; a joint reading the modulus across the grain softens them a hundredfold.
#[test]
fn a_chain_of_chunks_bends_as_its_member() {
    use crate::construction::fracture::Grain;
    use crate::construction::schema::SurfaceFrame;
    // Fixture member: five 0.8 m lengths of a 0.005 m² section.
    let (n, s, area, tip) = (5_usize, 0.8_f32, 0.005_f32, 1000.0_f64);
    let wood = Material::shipped("Wood", SurfaceFrame::Grain([1.0, 0.0, 0.0]));
    let Grain::Laid { along, .. } = wood.grain else {
        panic!("a laid grained material holds its grain");
    };
    let chunks = (0..n)
        .map(|i| Chunk {
            volume: s * area,
            centroid: Vec3::X * (i as f32 + 0.5) * s,
            mass: wood.density * s * area,
            material: wood,
        })
        .collect();
    let bond = Bond::Bonded(wood.seam);
    let joints = (0..n)
        .map(|i| {
            let side = if i == 0 {
                Side::Ground
            } else {
                Side::Chunk(i - 1)
            };
            joint(i, side, Vec3::X * i as f32 * s, Vec3::X, area, bond)
        })
        .collect();
    let structure = structure(chunks, vec![0; n], joints);
    let state = State::new(&structure);
    let kernel = Kernel::of(
        &structure,
        &state,
        &(0..n).collect::<Vec<_>>(),
        &StiffnessCache::default(),
    )
    .0;
    let arm = DVec3::X * f64::from(s) / 2.0;
    let mut loads = vec![Wrench::default(); n];
    loads[n - 1] = Wrench::at(DVec3::NEG_Y * tip, arm);
    let field = kernel.factor.solve(&loads);
    let deflection = -(field[n - 1].linear + field[n - 1].angular.cross(arm)).y;
    let (s, area) = (f64::from(s), f64::from(area));
    let inertia = area * area / (4.0 * std::f64::consts::PI);
    let n = n as f64;
    let bending = tip * s.powi(3) / (along.youngs_modulus * inertia) * (n.powi(3) / 3.0 + n / 6.0);
    let slip = tip * s * (n - 0.5) / (area * wood.shear_modulus);
    assert!(
        (deflection - (bending + slip)).abs() <= 1e-6 * (bending + slip),
        "tip deflection {deflection} m against the chain's {} m",
        bending + slip
    );
}

/// DAMAGE INSIDE A PART LOWERS ITS INTERFACE'S CAPACITY ONLY THROUGH THE JOINT AREA LEFT. The
/// two-cube wall part below loses one cube to wear; its base interface keeps one ground disk, under
/// the remaining cube's centre. DERIVED single-disk capacity, pushed at height z: P* z =
/// (f_t + W₁ / A) A r / 4, below the intact two-disk capacity.
#[test]
fn damage_inside_a_part_lowers_its_base_capacity_through_the_joints_left() {
    let (s, side, area, tensile) = (0.2_f32, 0.4_f32, 0.04_f32, 1.0e5_f32);
    let bond = Bond::Bonded(seam(tensile, 1e9));
    let chunks = vec![
        cube(Vec3::new(-s, side / 2.0, 0.0), side),
        cube(Vec3::new(s, side / 2.0, 0.0), side),
    ];
    let joints = vec![
        joint(
            0,
            Side::Chunk(1),
            Vec3::new(0.0, side / 2.0, 0.0),
            Vec3::X,
            0.16,
            bond,
        ),
        joint(
            0,
            Side::Ground,
            Vec3::new(-s, 0.0, 0.0),
            Vec3::Y,
            area,
            bond,
        ),
        joint(1, Side::Ground, Vec3::new(s, 0.0, 0.0), Vec3::Y, area, bond),
    ];
    let structure = structure(chunks, vec![0, 0], joints);
    let mut state = State::new(&structure);
    let volume = structure.chunks[0].volume;
    assert!(super::super::wear(&structure, &mut state, 0, volume));
    let weight = f64::from(structure.chunks[1].mass) * g();
    let (a, z) = (f64::from(area), f64::from(side));
    let r = (a / std::f64::consts::PI).sqrt();
    let limit = (f64::from(tensile) + weight / a) * a * r / (4.0 * z);
    let s64 = f64::from(s);
    let intact =
        (f64::from(tensile) + weight / a) * a * (2.0 * s64 * s64 + r * r / 2.0) / ((s64 + r) * z);
    assert!(limit < intact, "{limit} N against the intact {intact} N");
    let push = |factor: f64| {
        press(
            1,
            Vec3::new(s, side, 0.0),
            Vec3::X * (factor * limit) as f32,
        )
    };
    let mut assessment = Assessment::default();
    assert!(tick(&structure, &mut state, &mut assessment, &[push(0.98)]).is_empty());
    let interface = &assessment.graph.interfaces[0];
    assert_eq!((interface.b, interface.bonded.len()), (None, 1));
    let failures = tick(&structure, &mut state, &mut assessment, &[push(1.02)]);
    assert!(
        failures.len() == 1 && failures[0].cause == Cause::Tension,
        "{failures:?}"
    );
}

/// A WALL PART IS PUSHED OVER AT ITS BASE INTERFACE'S CAPACITY. Two cubes are one part on two
/// ground disks at x = ±s. DERIVED Navier capacity of that two-disk section, pushed at height z:
/// P* z = (f_t + W / 2A) A (2 s² + r²/2) / (s + r). Below it nothing changes and a held press
/// costs no solve; past it the base cracks whole, then tips (its moment over its weight leaves
/// the disks' hull) and the part is released.
#[test]
fn a_wall_part_is_pushed_over_at_its_base_capacity() {
    let (s, side, area, tensile) = (0.2_f32, 0.4_f32, 0.04_f32, 1.0e5_f32);
    let bond = Bond::Bonded(seam(tensile, 1e9));
    let chunks = vec![
        cube(Vec3::new(-s, side / 2.0, 0.0), side),
        cube(Vec3::new(s, side / 2.0, 0.0), side),
    ];
    let joints = vec![
        joint(
            0,
            Side::Chunk(1),
            Vec3::new(0.0, side / 2.0, 0.0),
            Vec3::X,
            0.16,
            bond,
        ),
        joint(
            0,
            Side::Ground,
            Vec3::new(-s, 0.0, 0.0),
            Vec3::Y,
            area,
            bond,
        ),
        joint(1, Side::Ground, Vec3::new(s, 0.0, 0.0), Vec3::Y, area, bond),
    ];
    let structure = structure(chunks, vec![0, 0], joints);
    let weight = 2.0 * f64::from(structure.chunks[0].mass) * g();
    let (a, s, z) = (f64::from(area), f64::from(s), f64::from(side));
    let r2 = a / std::f64::consts::PI;
    let limit = (f64::from(tensile) + weight / (2.0 * a)) * a * (2.0 * s * s + r2 / 2.0)
        / ((s + r2.sqrt()) * z);
    assert!(
        limit * z > weight * (s + r2.sqrt()),
        "the fixture tips once cracked"
    );
    let push = |factor: f64| {
        press(
            1,
            Vec3::new(s as f32, side, 0.0),
            Vec3::X * (factor * limit) as f32,
        )
    };
    let mut state = State::new(&structure);
    let mut assessment = Assessment::default();
    assert!(tick(&structure, &mut state, &mut assessment, &[push(0.98)]).is_empty());
    assert_eq!(
        assessment.graph.parts.len(),
        1,
        "two chunks of one element are one part"
    );
    let (_, solves) = assessment.advance(
        &structure,
        &mut state,
        &[push(0.98)],
        Vec3::ZERO,
        STEP,
        false,
    );
    assert_eq!(
        (solves, assessment.work),
        (0, 0),
        "a held press reuses its field"
    );
    let failures = tick(&structure, &mut state, &mut assessment, &[push(1.02)]);
    assert_eq!(failures.len(), 2, "the base cracks whole: {failures:?}");
    assert!(failures.iter().all(|f| f.cause == Cause::Tension));
    let failures = tick(&structure, &mut state, &mut assessment, &[push(1.02)]);
    assert!(
        failures.len() == 2 && failures.iter().all(|f| f.cause == Cause::Tip),
        "{failures:?}"
    );
    assert_eq!(assessment.support, vec![vec![0, 1]]);
}

/// A PART RESTING ON TWO OTHERS BEARS HALF ITS WEIGHT ON EACH, AND SLIPS PAST FRICTION. A slab
/// rests (no bond) on two buried piers at x = ±s. DERIVED: each rest bears W / 2; a push P in the
/// rests' plane loads each with P / 2 of shear, so both slip once P > μ W, μ the pair friction.
/// Nothing else holds the slab tangentially, so the slip is a mechanism: its rests separate and
/// it is released.
#[test]
fn a_part_resting_on_two_others_bears_and_slips_at_friction() {
    let (s, side, area) = (1.0_f32, 0.4_f32, 0.04_f32);
    let chunks = vec![
        cube(Vec3::new(-s, -side / 2.0, 0.0), side),
        cube(Vec3::new(s, -side / 2.0, 0.0), side),
        cube(Vec3::new(0.0, side / 2.0, 0.0), side),
    ];
    let joints = vec![
        joint(
            2,
            Side::Chunk(0),
            Vec3::new(-s, 0.0, 0.0),
            Vec3::Y,
            area,
            Bond::Resting,
        ),
        joint(
            2,
            Side::Chunk(1),
            Vec3::new(s, 0.0, 0.0),
            Vec3::Y,
            area,
            Bond::Resting,
        ),
    ];
    let structure = structure(chunks, vec![0, 1, 2], joints).burying(&[true, true, false]);
    let weight = f64::from(structure.chunks[2].mass) * g();
    let mu = bondsolve::pair_friction(&structure, &structure.joints[0]);
    let push = |factor: f64| press(2, Vec3::ZERO, Vec3::X * (factor * mu * weight) as f32);
    let mut state = State::new(&structure);
    let mut assessment = Assessment::default();
    assert!(tick(&structure, &mut state, &mut assessment, &[push(0.98)]).is_empty());
    close(
        -reaction(&assessment, 2, Some(0)).y,
        weight / 2.0,
        "left rest",
    );
    close(
        -reaction(&assessment, 2, Some(1)).y,
        weight / 2.0,
        "right rest",
    );
    let failures = tick(&structure, &mut state, &mut assessment, &[push(1.02)]);
    assert!(
        failures.len() == 2 && failures.iter().all(|f| f.cause == Cause::Slide),
        "{failures:?}"
    );
    assert_eq!(assessment.support, vec![vec![2]]);
}

/// Fixture: a 0.4 m block resting on a slope of angle `theta` by a 0.16 m² ground rest, fixed to a
/// buried post uphill by a soft fixing of 0.01 m² (1/1000 of the bulk slope), so the rest carries
/// nearly all of the shear while it sticks.
fn sloped_block(theta: f64) -> Structure {
    let (side, rest_area, fixing_area) = (0.4_f32, 0.16_f32, 0.01_f32);
    let soft = Bond::Bonded(Seam {
        fixing: Some(super::super::Fixing {
            normal: 5.0e7,
            shear: 5.0e7,
        }),
        ..seam(1e9, 1e9)
    });
    let n = Vec3::new(-theta.sin() as f32, theta.cos() as f32, 0.0);
    let u = Vec3::new(theta.cos() as f32, theta.sin() as f32, 0.0);
    let centre = n * side / 2.0;
    structure(
        vec![cube(centre, side), cube(centre + u * side, side)],
        vec![0, 1],
        vec![
            joint(0, Side::Ground, Vec3::ZERO, n, rest_area, Bond::Resting),
            joint(
                0,
                Side::Chunk(1),
                centre + u * side / 2.0,
                u,
                fixing_area,
                soft,
            ),
        ],
    )
    .burying(&[false, true])
}

/// The [`sloped_block`] at `theta` as either level carries it, `rest` and `fixing` the wrenches
/// its rest and its fixing carry from the block's side. DERIVED, from the block's equilibrium: the
/// rest keeps bearing; below θ = atan μ it sticks, its shear under μN; above it the rest slips and
/// carries exactly μN against the slip, and the fixing the rest of the downhill weight, W sin θ −
/// μN.
fn slope_carries(structure: &Structure, theta: f64, rest: Wrench, fixing: Wrench) {
    let mu = bondsolve::pair_friction(structure, &structure.joints[0]);
    let weight = f64::from(structure.chunks[0].mass) * g();
    let normal = bondsolve::joint_normal(structure, &structure.joints[0]);
    let pressing = -rest.linear.dot(normal);
    let friction = (rest.linear + normal * pressing).length();
    assert!(pressing > 0.0, "θ = {theta}: the rest bears");
    if theta < mu.atan() {
        assert!(friction < mu * pressing, "below atan μ the rest sticks");
        return;
    }
    assert!(
        (friction - mu * pressing).abs() <= 1e-9 * weight,
        "a slipping rest carries exactly μN: {friction} N against {} N",
        mu * pressing
    );
    let uphill = DVec3::new(theta.cos(), theta.sin(), 0.0);
    let excess = weight * theta.sin() - friction;
    assert!(
        excess > 0.0,
        "friction alone does not hold the block above atan μ"
    );
    assert!(
        (-fixing.linear.dot(uphill) - excess).abs() <= 1e-6 * weight,
        "the fixing carries the excess: {} N against {excess} N",
        -fixing.linear.dot(uphill)
    );
}

/// A REST THAT SLIPS CARRIES COULOMB FRICTION AND HANDS THE EXCESS TO ITS PART'S OTHER
/// INTERFACE ([`slope_carries`]): above atan μ the rest slips with no tangential stiffness and the
/// fixing holds, nothing separates, and once friction settles the block costs nothing.
#[test]
fn a_slipping_rest_carries_friction_and_hands_the_excess_to_its_fixing() {
    let probe = sloped_block(0.0);
    let mu = bondsolve::pair_friction(&probe, &probe.joints[0]);
    let carried = |assessment: &Assessment, joint: usize| {
        let graph = &assessment.graph;
        let n = graph.parts.len();
        let e = graph
            .joints
            .iter()
            .position(|&j| j == joint)
            .expect("the joint is an edge");
        graph.edges[e].resultant(&graph.nodes, &assessment.answer[n..])
    };
    let settle_at = |theta: f64| {
        let structure = sloped_block(theta);
        let mut state = State::new(&structure);
        let mut assessment = Assessment::default();
        let failures = tick(&structure, &mut state, &mut assessment, &[]);
        assert!(failures.is_empty(), "θ = {theta}: {failures:?}");
        assert_eq!(
            (
                assessment.slipping.contains_key(&0),
                assessment.slipping.contains_key(&1)
            ),
            (theta > mu.atan(), false),
            "θ = {theta}: the rest slips above atan μ, the fixing holds"
        );
        slope_carries(
            &structure,
            theta,
            carried(&assessment, 0),
            carried(&assessment, 1),
        );
        (structure, state, assessment)
    };
    settle_at(0.8 * mu.atan());
    let (slip, mut state, mut assessment) = settle_at(1.2 * mu.atan());
    let (failures, solves) = assessment.advance(&slip, &mut state, &[], Vec3::ZERO, STEP, false);
    assert!(failures.is_empty());
    assert_eq!(
        (solves, assessment.work),
        (0, 0),
        "a settled slip costs nothing"
    );
}

/// A fixture running-bond wall of the game's environment destruction model: `courses` courses of
/// `bricks` bricks (length 0.24 m, height 0.08 m, thickness 0.12 m, fixture data), one element,
/// every joint bonded by `seam`, course 0 on the ground. Odd courses shift half a brick, with half
/// bricks at their ends. Returns it and each chunk's (course, left x, right x).
fn wall(courses: usize, bricks: usize, seam: Seam) -> (Structure, Vec<(usize, f32, f32)>) {
    let (l, h, t) = (0.24_f32, 0.08_f32, 0.12_f32);
    let material = brick();
    let mut chunks = Vec::new();
    let mut layout = Vec::new();
    for k in 0..courses {
        let cuts: Vec<f32> = if k % 2 == 0 {
            (0..=bricks).map(|i| i as f32 * l).collect()
        } else {
            std::iter::once(0.0)
                .chain((0..bricks).map(|i| (i as f32 + 0.5) * l))
                .chain(std::iter::once(bricks as f32 * l))
                .collect()
        };
        for w in cuts.windows(2) {
            let volume = (w[1] - w[0]) * h * t;
            chunks.push(Chunk {
                volume,
                centroid: Vec3::new((w[0] + w[1]) / 2.0, h * (k as f32 + 0.5), 0.0),
                mass: material.density * volume,
                material,
            });
            layout.push((k, w[0], w[1]));
        }
    }
    let bond = Bond::Bonded(seam);
    let mut joints = Vec::new();
    for (a, &(k, x0, x1)) in layout.iter().enumerate() {
        let y = h * k as f32;
        if k == 0 {
            joints.push(joint(
                a,
                Side::Ground,
                Vec3::new((x0 + x1) / 2.0, 0.0, 0.0),
                Vec3::Y,
                (x1 - x0) * t,
                bond,
            ));
        }
        for (b, &(kb, y0, y1)) in layout.iter().enumerate() {
            if kb == k && y0 == x1 {
                joints.push(joint(
                    a,
                    Side::Chunk(b),
                    Vec3::new(x1, y + h / 2.0, 0.0),
                    Vec3::X,
                    h * t,
                    bond,
                ));
            }
            let (lo, hi) = (x0.max(y0), x1.min(y1));
            if kb + 1 == k && hi > lo {
                joints.push(joint(
                    a,
                    Side::Chunk(b),
                    Vec3::new((lo + hi) / 2.0, y, 0.0),
                    Vec3::Y,
                    (hi - lo) * t,
                    bond,
                ));
            }
        }
    }
    let part_of = vec![0; chunks.len()];
    (structure(chunks, part_of, joints), layout)
}

/// A HOLE IN A STANDING WALL SETTLES WITH A FINITE FIELD, AND THE PIERS BESIDE IT STAND. A fixture
/// running-bond wall loses the middle bricks of its lowest courses. Its chunk graph is solved for
/// gravity, its joints judged at chunk scale (mortar tension included), and the part law then
/// judges the pieces. Invariant: the cascade ends with a finite field, and the wall beside the
/// opening, below its head, keeps standing. The bricks that drop, by where they sit against the
/// 45° triangle over the opening that arching leaves to a lintel (CLAIMED, NCMA TEK 17-01D), are
/// printed for the report: observations, never pins. With a no-tension seam they reach the free
/// top beside the triangle, the settle's known limit (the construction design's **Limits**; #445).
#[test]
fn a_hole_in_a_wall_settles_with_a_finite_field_and_its_piers_standing() {
    compute_pool();
    let (courses, bricks) = (12, 12);
    let (l, h) = (0.24_f32, 0.08_f32);
    for (label, mortar) in [
        ("shipped mortar", brick().seam),
        ("no-tension fixture mortar", seam(0.0, 0.0)),
    ] {
        let (structure, layout) = wall(courses, bricks, mortar);
        let mut live = crate::construction::breakage::Live::from_structure(structure, 1);
        let element_of = vec![0_u16; layout.len()];
        let (quiet, causes, _) = settle(&element_of, &mut live, |_| Vec::new());
        assert!(
            causes.is_empty(),
            "{label}: the intact wall stands: {causes:?}"
        );
        let (left, right, head) = (4.0 * l, 8.0 * l, 3.0 * h);
        let opening = |&(k, x0, x1): &(usize, f32, f32)| {
            (k as f32) * h < head && x0 >= left - 1e-4 && x1 <= right + 1e-4
        };
        let hole: Vec<usize> = (0..layout.len()).filter(|&c| opening(&layout[c])).collect();
        for &c in &hole {
            let volume = live.structure.chunks[c].volume;
            assert!(super::super::wear(
                &live.structure,
                &mut live.state,
                c,
                volume
            ));
        }
        let event = crate::construction::breakage::run_laws(
            &element_of,
            &mut live,
            &[],
            Vec::new(),
            Vec3::ZERO,
            STEP,
        );
        let event_work = live.assessment.work;
        let (ticks, mut causes, released) = settle(&element_of, &mut live, |_| Vec::new());
        for failure in &event.failures {
            *causes.entry(format!("{:?}", failure.cause)).or_default() += 1;
        }
        let middle = (left + right) / 2.0;
        let in_triangle = |&(k, x0, x1): &(usize, f32, f32)| {
            let y = (k as f32 + 0.5) * h - head;
            let x = (x0 + x1) / 2.0;
            y > 0.0 && (x - middle).abs() < (right - left) / 2.0 - y
        };
        let dropped: Vec<usize> = (0..layout.len())
            .filter(|&c| !hole.contains(&c) && !live.state.standing(c))
            .collect();
        let triangle = (0..layout.len())
            .filter(|&c| in_triangle(&layout[c]))
            .count();
        let inside = dropped.iter().filter(|&&c| in_triangle(&layout[c])).count();
        println!(
            "HOLE {label}: removed={} quiet_after={quiet} ticks={ticks} failures={causes:?} released={released:?} dropped={} triangle_bricks={triangle} dropped_in_triangle={inside} dropped_outside={} event_work={event_work}",
            hole.len(),
            dropped.len(),
            dropped.len() - inside,
        );
        // Each course from the top, the opening's middle at the centre: o stands, x dropped.
        for k in (0..courses).rev() {
            let row: String = (0..layout.len())
                .filter(|&c| layout[c].0 == k)
                .map(|c| match (hole.contains(&c), dropped.contains(&c)) {
                    (true, _) => ' ',
                    (false, true) => 'x',
                    (false, false) => 'o',
                })
                .collect();
            println!("HOLE {label} course {k:2}: {row}");
        }
        let beside =
            |&(k, x0, x1): &(usize, f32, f32)| (k as f32) * h < head && (x1 <= left || x0 >= right);
        assert!(
            dropped.iter().all(|&c| !beside(&layout[c])),
            "{label}: the piers beside the opening stand"
        );
    }
}

/// The rest normal stiffness of a fixture cube's ground rest of `area` under its bottom face, N/m:
/// the unit the reviewer's normalized fixtures state stiffness in.
fn rest_stiffness(block: &Chunk, area: f32) -> f64 {
    let probe = structure(
        vec![*block],
        vec![0],
        vec![joint(
            0,
            Side::Ground,
            block.centroid - Vec3::Y * block.volume.cbrt() / 2.0,
            Vec3::Y,
            area,
            Bond::Resting,
        )],
    );
    bondsolve::joint_edge(&probe, 0, 0, None, true).normal_stiffness
}

/// A fixture block of the game's environment destruction model standing on the origin, friction
/// ½, on a ground rest and fixed to a buried post by a fixing whose translational stiffness in the
/// x–y plane is `fixing` (in units of the rest's normal stiffness). Both patches lie at the centre
/// of its bottom face, under its centroid, so its weight and every patch force meet on one
/// vertical and translation and rotation decouple. The post's surface has no friction. Returns the
/// structure and its fixing's area.
fn oblique(fixing: [[f64; 2]; 2], cohesion: impl Fn(f64, f32) -> f32) -> (Structure, f32) {
    let (side, rest_area, fixing_area) = (0.4_f32, 0.04_f32, 0.01_f32);
    let mut block = cube(Vec3::Y * side / 2.0, side);
    block.material.friction = 0.5;
    let k = rest_stiffness(&block, rest_area);
    let weight = f64::from(block.mass) * g();
    // DERIVED eigen-decomposition of the symmetric 2×2 stiffness.
    let [[a, b], [_, c]] = fixing;
    let mean = (a + c) / 2.0;
    let spread = (((a - c) / 2.0).powi(2) + b * b).sqrt();
    let (stiff, soft) = (mean + spread, mean - spread);
    let normal = DVec3::new(b, stiff - a, 0.0).normalize();
    let seam = Seam {
        fixing: Some(super::super::Fixing {
            normal: (stiff * k / f64::from(fixing_area)) as f32,
            shear: (soft * k / f64::from(fixing_area)) as f32,
        }),
        ..seam(1e12, cohesion(weight, fixing_area))
    };
    // The post lies beyond the fixing's plane, which the fixing's normal faces the block across.
    let mut post = cube(-normal.as_vec3() * side / 2.0, side);
    post.material.friction = 0.0;
    let structure = structure(
        vec![block, post],
        vec![0, 1],
        vec![
            joint(
                0,
                Side::Ground,
                Vec3::ZERO,
                Vec3::Y,
                rest_area,
                Bond::Resting,
            ),
            joint(
                0,
                Side::Chunk(1),
                Vec3::ZERO,
                normal.as_vec3(),
                fixing_area,
                Bond::Bonded(seam),
            ),
        ],
    )
    .burying(&[false, true]);
    (structure, fixing_area)
}

/// DERIVED slipped state of [`oblique`] under its weight W (units W and the rest stiffness k):
/// with the rest slipping toward +x at friction μN, `[[a, b], [b, c + 1]] u = (−μN, −W)` and
/// `N = −u_y`, so `u_y = −W / ((c + 1) − b (b − μ) / a)` and `u_x = −(b − μ) u_y / a`. Returns
/// the rest's compression and the fixing's force on the block's side, in W.
fn oblique_slipped(fixing: [[f64; 2]; 2], mu: f64) -> (f64, DVec3) {
    let [[a, b], [_, c]] = fixing;
    let y = -1.0 / ((c + 1.0) - b * (b - mu) / a);
    let x = -(b - mu) * y / a;
    (-y, DVec3::new(a * x + b * y, b * x + c * y, 0.0))
}

/// SATURATED FRICTION CONVERGES BY CONSTRUCTION. The reviewer's fixture: a block of weight W on
/// a rest of normal stiffness k at μ = ½, with an oblique fixing of stiffness k [[1, 3], [3, 9.5]].
/// A fixed point on the friction force alternates there (`f ← W/3 − f`); friction solved as a
/// term of the system settles in the tick it slips, at the DERIVED N = W/3 and μN = W/6, and the
/// next tick costs nothing.
#[test]
fn friction_in_the_system_settles_where_a_fixed_point_cycles() {
    let fixing = [[1.0, 3.0], [3.0, 9.5]];
    let (structure, _) = oblique(fixing, |_, _| 1e12);
    let weight = f64::from(structure.chunks[0].mass) * g();
    let mut state = State::new(&structure);
    let mut assessment = Assessment::default();
    let failures = tick(&structure, &mut state, &mut assessment, &[]);
    assert!(failures.is_empty(), "{failures:?}");
    assert!(assessment.slipping.contains_key(&0), "the rest slips");
    let mu = bondsolve::pair_friction(&structure, &structure.joints[0]);
    let (pressing, _) = oblique_slipped(fixing, mu);
    let graph = &assessment.graph;
    let n = graph.parts.len();
    let e = graph
        .joints
        .iter()
        .position(|&j| j == 0)
        .expect("the rest is an edge");
    let rest = graph.edges[e].resultant(&graph.nodes, &assessment.answer[n..]);
    let normal = graph.edges[e].normal;
    close(-rest.linear.dot(normal) / weight, pressing, "N / W");
    close(
        (rest.linear - normal * rest.linear.dot(normal)).length() / weight,
        mu * pressing,
        "μN / W",
    );
    let (failures, solves) =
        assessment.advance(&structure, &mut state, &[], Vec3::ZERO, STEP, false);
    assert!(failures.is_empty());
    assert_eq!(
        (solves, assessment.work),
        (0, 0),
        "a settled slip costs nothing"
    );
    assert!(!assessment.needs_tick());
}

/// STRENGTH IS JUDGED ON THE SETTLED CONTACT FIELD ONLY. The reviewer's fixture with fixing
/// stiffness k [[1, 2], [2, 5]]: DERIVED, the settled fixing carries a shear of ≈ 0.101 W / A
/// (from [`oblique_slipped`] at the rest's friction), while a first slipped iterate of a fixed
/// point reads ≈ 0.146 W / A. A cohesion above the settled demand, that shear less the pair's
/// friction on the settled compression ([`bondsolve::pair_friction`]), holds; one below it cracks.
#[test]
fn a_fixing_cracks_only_past_its_settled_demand() {
    let fixing = [[1.0, 2.0], [2.0, 5.0]];
    let (probe, area) = oblique(fixing, |_, _| 1e12);
    let rest = bondsolve::pair_friction(&probe, &probe.joints[0]);
    let (_, force) = oblique_slipped(fixing, rest);
    let normal = probe.joints[1].normal.as_dvec3();
    let shear = (force - normal * force.dot(normal)).length();
    assert!(
        (shear - 0.101).abs() < 1e-3,
        "DERIVED settled shear {shear} W / A"
    );
    // The carried force pulls the fixing open along its normal and presses it shut against it.
    let compression = (-force.dot(normal)).max(0.0);
    let demand = shear - bondsolve::pair_friction(&probe, &probe.joints[1]) * compression;
    assert!(
        demand > 0.0,
        "premise: the settled shear outruns the fixing's friction ({demand} W / A)"
    );
    for (factor, cracks) in [(1.15, false), (0.9, true)] {
        let (structure, _) = oblique(fixing, |weight, area| {
            (factor * demand * weight / f64::from(area)) as f32
        });
        let mut state = State::new(&structure);
        let mut assessment = Assessment::default();
        let failures = tick(&structure, &mut state, &mut assessment, &[]);
        assert_eq!(
            failures
                .iter()
                .any(|f| f.joint == 1 && f.cause == Cause::Shear),
            cracks,
            "cohesion {factor} × the settled demand ({area} m²): {failures:?}"
        );
    }
}

/// A SEAM OPENS WHERE ITS PULL'S SHARE OF ITS PULL STRENGTH AND ITS BENDING'S SHARE OF ITS BENDING
/// STRENGTH SUM TO ONE (EN 1995-1-1 eq. 6.17), a compression closing the rim fibre's bending
/// tension: anywhere on that line [`bondsolve::Traction::tension`] reads the pull strength. The
/// part verdict and the kernel read every seam's opening by it. Mutant: the bending share dropped,
/// so a seam bent to its bending strength reads a pull of that strength. Fixture strengths, the
/// bending strength twice the pull's.
#[test]
fn a_seam_opens_where_its_pull_and_bending_shares_sum_to_one() {
    let seam = Seam {
        bending: 2.0e6,
        ..seam(1.0e6, 0.0)
    };
    let (f_t, f_m) = (f64::from(seam.tensile), f64::from(seam.bending));
    for (pull, bending) in [
        (f_t, 0.0),
        (0.0, f_m),
        (0.25 * f_t, 0.75 * f_m),
        (-0.5 * f_m, 1.5 * f_m),
    ] {
        let tension = bondsolve::Traction {
            pull,
            bending,
            shear: 0.0,
        }
        .tension(&seam);
        assert!(
            (tension / f_t - 1.0).abs() < 1e-12,
            "pull {pull} Pa, bending {bending} Pa: {tension} Pa"
        );
    }
}

/// A member of square section `side` along a grain `ŷ`, cut by one seam through the origin tilted
/// `tilt` (rad) from square to the grain about `x̂`: chunk 1 above it and chunk 0, buried, below,
/// both of `wood` laid along `ŷ`, the face a parallelogram of the member's section seen along the
/// grain. Fixture geometry.
fn member(wood: Material, side: f32, tilt: f32) -> Structure {
    let normal = Vec3::new(0.0, tilt.cos(), tilt.sin());
    let half = side / 2.0;
    let face = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(x, z)| Vec3::new(x * half, -z * half * tilt.tan(), z * half));
    let chunk = |y: f32| Chunk {
        volume: side.powi(3),
        centroid: Vec3::new(0.0, y, 0.0),
        mass: wood.density * side.powi(3),
        material: wood,
    };
    let seam = joint(
        1,
        Side::Chunk(0),
        Vec3::ZERO,
        normal,
        side * side / tilt.cos(),
        wood.seam_bond(false),
    );
    let patch = bondsolve::Patch::face(&seam, &face).expect("the member's face is its seam's");
    let mut structure = structure(vec![chunk(-side), chunk(side)], vec![0, 0], vec![seam]);
    structure.geometry = bondsolve::Geometry::Faces(std::iter::once(patch).collect());
    structure.burying(&[true, false])
}

/// A GRAINED MEMBER CUT BY ONE SEAM PARTS WHERE BOTH ITS SHADOWS HAVE FAILED, so at its row's
/// values along the grain until the seam's tilt lets its grain shadow outlast them: the grain seam
/// law ([`super::super::Grained`]), on which a trunk's strength not resting on its cut's tilt
/// relies. The kernel judges a [`member`] of side `a` cut at tilt θ about `x̂`, pulled along its
/// grain and bent about `x̂` and about `ẑ`. DERIVED: the section shadow is the `a × a` section,
/// which parts at the along pull `f_t a²` and bending `f_m a³ / 6`; the grain shadow, `a` by
/// `a tanθ` of normal `ẑ`, fails pulled at `σ = τ tanθ` (its shear `σ / tanθ` against the row's
/// `τ`), bent about `x̂` at `σ = f_⊥ tan²θ` (its bending `σ / tan²θ` against the across bending
/// `f_⊥`), and bent about `ẑ`, a twist on it, at `σ = τ sinθ / cos²θ` (its corner shear,
/// `σ cos²θ / sinθ`). So on the shipped row the along values hold to 76°, 75.5° and 62° for this
/// square section; the twist's bound rests on the section's aspect. The grain shadow governs every
/// load at the steepest tilt, a premise asserted, so dropping its check moves a parting whatever
/// row the test reads. Mutants, each run once: Hankinson's form at the seam's normal parts the 24°
/// member pulled at 13 of its 36 MPa; the grain shadow's check dropped parts the 80° member at the
/// along values; the section shadow's dropped parts every tilted member at its grain shadow's
/// strength. Fixture: the shipped spruce row and a 0.1 m member, its weight under 1e-4 of each
/// parting load.
#[test]
fn a_grained_member_cut_by_one_seam_parts_where_both_its_shadows_have_failed() {
    use crate::construction::schema::SurfaceFrame;
    const STEEPEST: f32 = 80.0;
    let wood = Material::shipped("GreenNorwaySpruce", SurfaceFrame::Grain([0.0, 1.0, 0.0]));
    let grained = wood.grained().expect("the fixture row bears by a grain");
    let [f_t, f_m, f_across, tau] = [
        grained.along.tensile,
        grained.along.bending,
        grained.across.bending,
        grained.across.shear.cohesion,
    ]
    .map(f64::from);
    let a = 0.1_f32;
    let side = f64::from(a);
    for degrees in [0.0_f32, 24.0, 45.0, 60.0, STEEPEST] {
        let structure = member(wood, a, degrees.to_radians());
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (sin, cos, tan) = (f64::from(sin), f64::from(cos), f64::from(sin / cos));
        let state = State::new(&structure);
        let kernel = Kernel::of(&structure, &state, &[1], &StiffnessCache::default()).0;
        // Per load: its direction, its section's value along the grain and its grain shadow's,
        // Pa, and its section's modulus, m² pulled and m³ bent.
        let bent = side.powi(3) / 6.0;
        for (what, linear, angular, along, grain_shadow, modulus) in [
            ("pulled", DVec3::Y, DVec3::ZERO, f_t, tau * tan, side * side),
            (
                "bent about x",
                DVec3::ZERO,
                DVec3::X,
                f_m,
                f_across * tan * tan,
                bent,
            ),
            (
                "bent about z",
                DVec3::ZERO,
                DVec3::Z,
                f_m,
                tau * sin / (cos * cos),
                bent,
            ),
        ] {
            if degrees == STEEPEST {
                assert!(
                    grain_shadow > along,
                    "premise: the grain shadow governs the {STEEPEST}° member {what}"
                );
            }
            let parting = along.max(grain_shadow) * modulus;
            for (factor, parts) in [(0.99, false), (1.01, true)] {
                let load = Wrench {
                    linear: linear * parting * factor,
                    angular: angular * parting * factor,
                };
                let hold = kernel.hold(&structure, &[load]);
                assert_eq!(
                    hold.failures.iter().any(|f| f.joint == 0),
                    parts,
                    "{degrees}°, {what} at {factor} of its row's values: {:?}",
                    hold.failures
                );
            }
        }
    }
}

/// A REST BEARS ON ITS OWN, WHATEVER BOND SHARES ITS FACE. A block rests on a buried pier and is
/// fixed to it by a fixture fixing 1/500 as stiff as the rest, both centred under the block: the
/// rest's two sides each bend as one block does alone, and the fixing is 1/1000 of that. An
/// uplift P past its weight W lifts the rest, so the fixing carries all of P − W (DERIVED); at
/// P − W = 1.5 f_t A it cracks in tension. A bilateral rest would shield it to (P − W) / 501.
#[test]
fn an_uplift_opens_the_rest_and_the_fixing_carries_it_all() {
    let (side, rest_area, fixing_area, tensile) = (0.4_f32, 0.04_f32, 0.01_f32, 1.0e5_f32);
    let block = cube(Vec3::new(0.0, side / 2.0, 0.0), side);
    let k = rest_stiffness(&block, rest_area);
    let weight = f64::from(block.mass) * g();
    let slope = (k / 1000.0 / f64::from(fixing_area)) as f32;
    let fixing = Bond::Bonded(Seam {
        fixing: Some(super::super::Fixing {
            normal: slope,
            shear: slope,
        }),
        ..seam(tensile, 1e12)
    });
    let structure = structure(
        vec![block, cube(Vec3::new(0.0, -side / 2.0, 0.0), side)],
        vec![0, 1],
        vec![
            joint(
                0,
                Side::Chunk(1),
                Vec3::ZERO,
                Vec3::Y,
                rest_area,
                Bond::Resting,
            ),
            joint(0, Side::Chunk(1), Vec3::ZERO, Vec3::Y, fixing_area, fixing),
        ],
    )
    .burying(&[false, true]);
    let uplift = weight + 1.5 * f64::from(tensile * fixing_area);
    let mut state = State::new(&structure);
    let mut assessment = Assessment::default();
    let failures = tick(
        &structure,
        &mut state,
        &mut assessment,
        &[press(
            0,
            Vec3::new(0.0, side / 2.0, 0.0),
            Vec3::Y * uplift as f32,
        )],
    );
    assert!(
        failures
            .iter()
            .any(|f| f.joint == 0 && f.cause == Cause::LiftForce),
        "the rest lifts: {failures:?}"
    );
    let crack = failures
        .iter()
        .find(|f| f.joint == 1)
        .expect("the fixing fails");
    assert_eq!(crack.cause, Cause::Tension);
    close(
        f64::from(crack.demand) * f64::from(fixing_area),
        uplift - weight,
        "the fixing's tension times its area",
    );
}

/// THE COULOMB CAPACITY BOUNDS THE TWIST. A slab rests on one fixture disk of radius R under its
/// centre; equal and opposite pushes make a pure yaw couple T. DERIVED: a uniform-pressure patch
/// holds T up to μ W ρ, ρ = √(trace Q) = R / √2 its polar radius of gyration. Below it the slab
/// holds; past it the rest slips, nothing else holds the twist, and the slab is released.
#[test]
fn a_yaw_couple_past_the_twist_capacity_slips_the_rest() {
    let (side, area, arm) = (0.4_f32, 0.04_f32, 0.15_f32);
    let structure = structure(
        vec![
            cube(Vec3::new(0.0, -side / 2.0, 0.0), side),
            cube(Vec3::new(0.0, side / 2.0, 0.0), side),
        ],
        vec![0, 1],
        vec![joint(
            1,
            Side::Chunk(0),
            Vec3::ZERO,
            Vec3::Y,
            area,
            Bond::Resting,
        )],
    )
    .burying(&[true, false]);
    let weight = f64::from(structure.chunks[1].mass) * g();
    let mu = bondsolve::pair_friction(&structure, &structure.joints[0]);
    let radius = (f64::from(area) / std::f64::consts::PI).sqrt();
    let limit = mu * weight * radius / 2.0_f64.sqrt();
    let couple = |factor: f64| {
        let push = (factor * limit / (2.0 * f64::from(arm))) as f32;
        [
            press(1, Vec3::new(0.0, side / 2.0, arm), Vec3::X * push),
            press(1, Vec3::new(0.0, side / 2.0, -arm), Vec3::NEG_X * push),
        ]
    };
    let mut state = State::new(&structure);
    let mut assessment = Assessment::default();
    assert!(tick(&structure, &mut state, &mut assessment, &couple(0.98)).is_empty());
    assert!(assessment.slipping.is_empty(), "below μ W ρ the rest holds");
    let failures = tick(&structure, &mut state, &mut assessment, &couple(1.02));
    assert!(
        !failures.is_empty() && failures.iter().all(|f| f.cause == Cause::Slide),
        "{failures:?}"
    );
    assert_eq!(assessment.support, vec![vec![1]]);
}

/// A FACE'S FRICTION IS THE SUM OF ITS PATCHES' μᵢNᵢ. A slab rests off-centre on one buried part
/// through two equal patches of different pair friction. DERIVED: the patches bear
/// `Nᵢ = W/2 ∓ W x s / (2 s² + r²/2)` (the lintel's lever), and a push in the face's plane slips
/// the face past `μ₁N₁ + μ₂N₂`, not past the area-mean μ times W.
#[test]
fn a_mixed_friction_face_holds_the_sum_of_its_patches() {
    let (s, side, area, x) = (0.5_f32, 0.4_f32, 0.04_f32, 0.3_f32);
    let mut chunks = vec![
        cube(Vec3::new(-s, -side / 2.0, 0.0), side),
        cube(Vec3::new(s, -side / 2.0, 0.0), side),
        cube(Vec3::new(x, side / 2.0, 0.0), side),
    ];
    chunks[0].material.friction = 0.1;
    chunks[1].material.friction = 0.9;
    chunks[2].material.friction = 0.5;
    let bond = Bond::Bonded(seam(1e12, 1e12));
    let structure = structure(
        chunks,
        vec![0, 0, 1],
        vec![
            joint(
                0,
                Side::Chunk(1),
                Vec3::new(0.0, -side / 2.0, 0.0),
                Vec3::X,
                area,
                bond,
            ),
            joint(
                2,
                Side::Chunk(0),
                Vec3::new(-s, 0.0, 0.0),
                Vec3::Y,
                area,
                Bond::Resting,
            ),
            joint(
                2,
                Side::Chunk(1),
                Vec3::new(s, 0.0, 0.0),
                Vec3::Y,
                area,
                Bond::Resting,
            ),
        ],
    )
    .burying(&[true, true, false]);
    let weight = f64::from(structure.chunks[2].mass) * g();
    let (s, x) = (f64::from(s), f64::from(x));
    let lever = weight * x * s / (2.0 * s * s + f64::from(area) / std::f64::consts::PI / 2.0);
    let mu = |j: usize| bondsolve::pair_friction(&structure, &structure.joints[j]);
    let limit = mu(1) * (weight / 2.0 - lever) + mu(2) * (weight / 2.0 + lever);
    let mean = (mu(1) + mu(2)) / 2.0 * weight;
    assert!(
        (limit - mean).abs() > 0.05 * limit,
        "the fixture separates the two laws"
    );
    let push = |factor: f64| {
        [press(
            2,
            Vec3::new(x as f32, 0.0, 0.0),
            Vec3::X * (factor * limit) as f32,
        )]
    };
    let mut state = State::new(&structure);
    let mut assessment = Assessment::default();
    assert!(tick(&structure, &mut state, &mut assessment, &push(0.98)).is_empty());
    assert!(
        assessment.slipping.is_empty(),
        "below Σ μᵢNᵢ the face holds"
    );
    let failures = tick(&structure, &mut state, &mut assessment, &push(1.02));
    assert!(
        !failures.is_empty() && failures.iter().all(|f| f.cause == Cause::Slide),
        "{failures:?}"
    );
    assert_eq!(assessment.support, vec![vec![2]]);
}

/// A fixture ligament of the game's environment destruction model, one element: chunk 0 bonded
/// to the ground, chunk 1 beside it on a vertical joint of tensile strength `tensile`, chunk 2
/// under chunk 1 on the ground. Removing chunk 2 leaves chunk 1 a cantilever off chunk 0.
fn ligament(tensile: f32) -> Structure {
    let side = 0.4_f32;
    let strong = Bond::Bonded(seam(1e12, 1e12));
    structure(
        vec![
            cube(Vec3::new(-side / 2.0, 0.0, 0.0), side),
            cube(Vec3::new(side / 2.0, 0.0, 0.0), side),
            cube(Vec3::new(side / 2.0, -side, 0.0), side),
        ],
        vec![0, 0, 0],
        vec![
            joint(
                0,
                Side::Ground,
                Vec3::new(-side / 2.0, -side / 2.0, 0.0),
                Vec3::Y,
                0.16,
                strong,
            ),
            joint(
                1,
                Side::Chunk(0),
                Vec3::ZERO,
                Vec3::X,
                0.04,
                Bond::Bonded(seam(tensile, 1e12)),
            ),
            joint(
                1,
                Side::Chunk(2),
                Vec3::new(side / 2.0, -side / 2.0, 0.0),
                Vec3::Y,
                0.16,
                strong,
            ),
            joint(
                2,
                Side::Ground,
                Vec3::new(side / 2.0, -1.5 * side, 0.0),
                Vec3::Y,
                0.16,
                strong,
            ),
        ],
    )
}

/// The DERIVED Navier tension at the ligament's disk (area 0.04 m², radius r) carrying the moment
/// M: 4 M / (r A).
fn navier(moment: f64) -> f64 {
    let area = 0.04;
    let radius = (area / std::f64::consts::PI).sqrt();
    4.0 * moment / (radius * area)
}

/// Remove chunk 2 of [`ligament`] in the tick `loads` act, after an intact first tick.
fn open_hole(structure: &Structure, loads: &[Load]) -> (Vec<Failure>, State, Assessment) {
    let mut state = State::new(structure);
    let mut assessment = Assessment::default();
    assert!(tick(structure, &mut state, &mut assessment, &[]).is_empty());
    let volume = structure.chunks[2].volume;
    assert!(super::super::wear(structure, &mut state, 2, volume));
    let failures = tick(structure, &mut state, &mut assessment, loads);
    (failures, state, assessment)
}

/// A HOLE LEAVES A LIGAMENT ITS OWN WEIGHT CRACKS. Removing the chunk under chunk 1 leaves it
/// hanging off chunk 0 inside one rigid part, so only the chunk-scale solve sees the ligament.
/// DERIVED: it carries the moment W d, d the lever of chunk 1's centre, so it holds while
/// f_t > 4 W d / (r A); below that it cracks, and the next tick the part law tips chunk 1 off
/// its cracked face and releases it.
#[test]
fn a_hole_leaves_a_ligament_its_own_weight_cracks() {
    compute_pool();
    let probe = ligament(1e12);
    let weight = f64::from(probe.chunks[1].mass) * g();
    let needed = navier(weight * 0.2);
    for (factor, cracks) in [(1.25, false), (0.8, true)] {
        let structure = ligament((factor * needed) as f32);
        let (failures, mut state, mut assessment) = open_hole(&structure, &[]);
        assert_eq!(
            failures
                .iter()
                .any(|f| f.joint == 1 && f.cause == Cause::Tension),
            cracks,
            "tensile strength {factor} × 4 W d / (r A): {failures:?}"
        );
        tick(&structure, &mut state, &mut assessment, &[]);
        let released: Vec<Vec<usize>> = if cracks { vec![vec![1]] } else { Vec::new() };
        assert_eq!(assessment.support, released);
    }
}

/// A PRESS BESIDE A HOLE LOADS THE LIGAMENT NEXT TO IT. A press P on the free end of the ligament
/// in the tick the hole opens: DERIVED, the ligament carries W d + P L, so a tensile strength
/// holding its weight cracks once P > P* = (f_t r A / 4 − W d) / L.
#[test]
fn a_press_beside_a_hole_loads_the_ligament_next_to_it() {
    compute_pool();
    let probe = ligament(1e12);
    let weight = f64::from(probe.chunks[1].mass) * g();
    let tensile = 2.0 * navier(weight * 0.2);
    let structure = ligament(tensile as f32);
    let limit = (tensile / navier(1.0) - weight * 0.2) / 0.4;
    for (factor, cracks) in [(0.8, false), (1.2, true)] {
        let push = press(
            1,
            Vec3::new(0.4, 0.0, 0.0),
            Vec3::NEG_Y * (factor * limit) as f32,
        );
        let (failures, _, _) = open_hole(&structure, &[push]);
        assert_eq!(
            failures
                .iter()
                .any(|f| f.joint == 1 && f.cause == Cause::Tension),
            cracks,
            "a press {factor} × P*: {failures:?}"
        );
    }
}

/// A fixture block pair hung on a sliver: chunk 0 buried, chunk 1 on it by a disk joint of
/// `sliver` m², chunk 2 beside chunk 1 on a 0.04 m² joint, each chunk its own element. Both
/// joints bond at a fixture strength nothing reaches.
fn hung(sliver: f32) -> Structure {
    let side = 0.4_f32;
    let bond = Bond::Bonded(seam(1e12, 1e12));
    structure(
        vec![
            cube(Vec3::new(0.0, -side / 2.0, 0.0), side),
            cube(Vec3::new(0.0, side / 2.0, 0.0), side),
            cube(Vec3::new(side, side / 2.0, 0.0), side),
        ],
        vec![0, 1, 2],
        vec![
            joint(1, Side::Chunk(0), Vec3::ZERO, Vec3::Y, sliver, bond),
            joint(
                2,
                Side::Chunk(1),
                Vec3::new(side / 2.0, side / 2.0, 0.0),
                Vec3::X,
                0.04,
                bond,
            ),
        ],
    )
    .burying(&[true, false, false])
}

/// A disk's rocking stiffness is `K_n A / 4π`, `K_n ∝ A` (bondsolve's joint law), so it scales
/// as `A²`. DERIVED: a 1e-8 m² sliver rocks 6e-14 as stiffly as the 0.04 m² joint beside it,
/// below the factor's 1e-9 mechanism resolution; a 1e-3 m² one rocks 6e-4 as stiffly, above it.
const SLIVERS: [(f32, bool); 2] = [(1e-8, true), (1e-3, false)];

/// A CHUNK SET HUNG ON A SLIVER IS A MECHANISM, AND THE SLIVER PARTS. The kernel of chunks 1 and 2
/// rocks freely on the sliver joint (DERIVED, [`SLIVERS`]): the joint its free motion moves, the
/// sliver, parts (`Slide`) in every event and the rest factors without it, the stiff joint
/// between the two chunks kept. Where the sliver holds, nothing parts. The crumble and the hole
/// solve both read this kernel; a mechanism is a game state, never a refusal.
#[test]
fn a_kernel_hung_on_a_sliver_parts_the_sliver() {
    for (sliver, loose) in SLIVERS {
        let structure = hung(sliver);
        let state = State::new(&structure);
        let kernel = Kernel::of(&structure, &state, &[1, 2], &StiffnessCache::default()).0;
        let hold = kernel.hold(&structure, &[Wrench::default(); 2]);
        let parted: Vec<_> = hold
            .failures
            .iter()
            .filter(|f| f.cause == Cause::Slide)
            .map(|f| f.joint)
            .collect();
        let expected = if loose { vec![0] } else { vec![] };
        assert_eq!(
            parted, expected,
            "a {sliver} m² sliver: {:?}",
            hold.failures
        );
        assert_eq!(hold.separated.contains(&0), loose, "a {sliver} m² sliver");
        assert!(
            hold.carried.iter().any(|&(j, _)| j == 1),
            "the stiff joint stays an edge"
        );
    }
}

/// A PART HUNG ON A SLIVER BY NO SLIPPING FACE IS A MECHANISM, AND THE SLIVER PARTS. The part law
/// on the same fixture: parts 1 and 2 rock freely on the sliver, which no slipping rest made, so
/// the joint the free motion moves separates (`Slide`) and connectivity releases both parts.
#[test]
fn a_part_hung_on_a_sliver_parts_the_sliver_and_is_released() {
    for (sliver, loose) in SLIVERS {
        let structure = hung(sliver);
        let mut state = State::new(&structure);
        let mut assessment = Assessment::default();
        let failures = tick(&structure, &mut state, &mut assessment, &[]);
        let parted: Vec<_> = failures
            .iter()
            .filter(|f| f.cause == Cause::Slide)
            .map(|f| f.joint)
            .collect();
        let expected = if loose { vec![0] } else { vec![] };
        assert_eq!(parted, expected, "a {sliver} m² sliver: {failures:?}");
        assert_eq!(state.separated[0], loose, "a {sliver} m² sliver");
        assert!(!state.separated[1], "the stiff joint holds");
        let released = if loose { vec![vec![1, 2]] } else { vec![] };
        assert_eq!(assessment.support, released, "a {sliver} m² sliver");
    }
}

/// A SLIPPING REST WHOSE FRICTION TURNS A DIAGONAL NEGATIVE IS STILL A MECHANISM. A block bears on
/// the ground by two slipping rests: one on a steep face `n = (0.96, 0.28, 0)` slipping up it,
/// along `t = (−0.28, 0.96, 0)`, one on a vertical face across `z`. DERIVED: the steep rest's
/// translation stiffness is `K_n (n − μ t) nᵀ`, rank one, so the block is free along `t`; its
/// `y` diagonal `K_n n_y (n_y − μ t_y)` is negative for the pair friction `μ > 0.29`, so a pivot
/// judged against it would pass the vanishing `y` pivot. Judged against its elastic diagonal
/// `K_n n_y²`, the factor finds the mechanism, and its free motion runs along `t`.
#[test]
fn a_friction_lowered_diagonal_still_finds_the_mechanism() {
    let side = 0.4_f32;
    let steep = Vec3::new(0.96, 0.28, 0.0);
    let chunks = vec![cube(Vec3::new(0.0, side / 2.0, 0.0), side)];
    let joints = vec![
        joint(0, Side::Ground, Vec3::ZERO, steep, 0.04, Bond::Resting),
        joint(
            0,
            Side::Ground,
            Vec3::new(0.0, side / 2.0, -side / 2.0),
            Vec3::Z,
            0.04,
            Bond::Resting,
        ),
    ];
    let structure = structure(chunks, vec![0], joints);
    let mu = bondsolve::pair_friction(&structure, &structure.joints[0]);
    let up = DVec3::new(-0.28, 0.96, 0.0);
    assert!(mu * up.y > 0.28, "the fixture friction turns the diagonal");
    let slip = |force: DVec3| Slip {
        force,
        twist: DVec3::ZERO,
    };
    let slipping = BTreeMap::from([(0, slip(up)), (1, slip(DVec3::X))]);
    let graph = Graph::of(&structure, &State::new(&structure), &slipping);
    let (failed, mechanisms) =
        *factor_cold(&graph.nodes, &graph.edges).expect_err("the block is free along t");
    let motion = failed.mode(mechanisms[0].column)[0].linear;
    let normal = graph.edges[0].normal;
    assert!(
        motion.dot(normal).abs() <= 1e-9 * motion.length(),
        "the free motion runs along the steep rest: {motion} against {normal}"
    );
}

/// A group that shatters on landing leaves many independent mechanisms at once: one failed
/// factorization reports them all, and their slipping rests part together. A mutant that stops
/// at the first fallen pivot pays one factorization per block, the cost this invariant removes
/// from the landing solve.
#[test]
fn one_factorization_parts_every_independent_mechanism() {
    use crate::cost::stages::Stages;
    let side = 0.4_f32;
    let blocks = [Vec3::ZERO, Vec3::X * 2.0];
    let chunks = blocks
        .iter()
        .map(|&at| cube(at + Vec3::Y * (side / 2.0), side))
        .collect();
    let joints = blocks
        .iter()
        .enumerate()
        .map(|(c, &at)| joint(c, Side::Ground, at, Vec3::Y, 0.04, Bond::Resting))
        .collect();
    let structure = structure(chunks, vec![0, 1], joints);
    let slip = Slip {
        force: DVec3::X,
        twist: DVec3::ZERO,
    };
    let mut assessment = Assessment {
        slipping: BTreeMap::from([(0, slip), (1, slip)]),
        ..Assessment::default()
    };
    let mut state = State::new(&structure);
    let stages = Stages::default();
    let lost = record_factors(Some(&stages), || assessment.rebuild(&structure, &mut state));
    assert_eq!(lost.iter().map(|f| f.joint).collect::<Vec<_>>(), vec![0, 1]);
    assert!(lost.iter().all(|f| f.cause == Cause::Slide));
    let counts = serde_json::to_value(stages.take_counts()).unwrap();
    assert_eq!(counts["factor_failures"], 1);
    assert_eq!(counts["factor_attempts"], 2);
}

fn shipped(id: &str) -> crate::construction::ConstructionLibrary {
    compute_pool();
    crate::construction::ConstructionLibrary::load(&crate::map::tests::shipped_assets(), [id])
}

/// Run the game's law pass on `live` with `loads` each tick until it rests: a tick with no
/// failure, no release, no solve and no work, after which the owner asks for no tick. Asserts a
/// finite field; returns the ticks taken, the failures by cause and the released groups.
fn settle(
    element_of: &[u16],
    live: &mut crate::construction::breakage::Live,
    loads: impl Fn(&crate::construction::breakage::Live) -> Vec<Load>,
) -> (usize, BTreeMap<String, usize>, Vec<usize>) {
    let (mut causes, mut released) = (BTreeMap::new(), Vec::new());
    for t in 0..crate::sim_tick::seconds(4) {
        let changes = crate::construction::breakage::run_laws(
            element_of,
            live,
            &loads(live),
            Vec::new(),
            Vec3::ZERO,
            STEP,
        );
        assert!(
            live.assessment
                .answer
                .iter()
                .all(|w| w.linear.is_finite() && w.angular.is_finite()),
            "tick {t}: a finite field"
        );
        for failure in &changes.failures {
            *causes.entry(format!("{:?}", failure.cause)).or_default() += 1;
        }
        released.extend(changes.groups.iter().map(|(group, _)| group.len()));
        if changes.failures.is_empty()
            && changes.groups.is_empty()
            && changes.solves == 0
            && live.assessment.work == 0
            && !live.assessment.needs_tick()
        {
            return (t as usize, causes, released);
        }
    }
    panic!("the owner did not come to rest within four seconds: {causes:?}, groups {released:?}");
}

fn live_of(kind: &crate::construction::ConstructionKind) -> crate::construction::breakage::Live {
    let mut live = crate::construction::breakage::Live::from_structure(
        Structure::clone(&kind.structure),
        kind.layout.elements.len(),
    );
    live.assessment = crate::construction::breakage::Assessed::new(kind.equilibrium.clone());
    live
}

/// THE UNIT HOUSE UNDER GRAVITY SETTLES AND THEN RESTS AT ZERO WORK. Its design's part graph is
/// factored once at load. Under gravity alone it settles in finitely many ticks with a finite
/// field, and once settled it solves nothing. Its census, its failures by cause and the groups
/// it releases are printed for the lane report: observations, never pins.
#[test]
fn the_unit_house_settles_under_gravity_and_rests_at_zero_work() {
    let library = shipped("house_1");
    let kind = library.get("house_1").expect("the library holds the house");
    let at_rest = &kind.equilibrium;
    let graph = &at_rest.graph;
    let bonded: usize = graph.interfaces.iter().map(|i| i.bonded.len()).sum();
    let push: usize = graph.interfaces.iter().map(|i| i.push.len()).sum();
    println!(
        "HOUSE parts={} fixed={} interfaces={} push_only={} ground={} bonded_joints={bonded} push_joints={push} unknowns={} factor_entries={} factor_ops={} solve_ops={} initial_failures={:?}",
        graph.parts.len(),
        graph.parts.iter().filter(|p| p.node.fixed).count(),
        graph.interfaces.len(),
        graph
            .interfaces
            .iter()
            .filter(|i| i.bonded.is_empty())
            .count(),
        graph.interfaces.iter().filter(|i| i.b.is_none()).count(),
        at_rest.factor.unknowns(),
        at_rest.factor.entries(),
        at_rest.factor.ops,
        at_rest.factor.solve_ops(),
        at_rest.initial_verdict,
    );
    let mut live = live_of(kind);
    let (ticks, causes, released) = settle(&kind.layout.element_of, &mut live, |_| Vec::new());
    println!("HOUSE GRAVITY ticks={ticks} failures={causes:?} released_group_sizes={released:?}");
    let assessment = &live.assessment;
    let graph = &assessment.graph;
    let n = graph.parts.len();
    // Each bonded joint's demand over its capacity in the settled sustained field.
    let (mut tension, mut shear) = ((0.0_f64, 0), (0.0_f64, 0));
    for interface in &graph.interfaces {
        for &e in &interface.bonded {
            let edge = &graph.edges[e];
            let joint = &kind.structure.joints[graph.joints[e]];
            let seam = joint.seam().expect("a bonded edge holds by a seam");
            let carried = edge.resultant(&graph.nodes, &assessment.answer[..n]);
            let traction = edge.stress(carried, edge.normal);
            let (t, s) = (traction.tension(&seam), traction.shear);
            let compression = (-carried.linear.dot(edge.normal) / edge.area).max(0.0);
            let holds = f64::from(seam.shear.cohesion)
                + bondsolve::pair_friction(&kind.structure, joint) * compression;
            for (worst, ratio) in [
                (&mut tension, t / f64::from(seam.tensile)),
                (&mut shear, s / holds),
            ] {
                if ratio > worst.0 {
                    *worst = (ratio, graph.joints[e]);
                }
            }
        }
    }
    // Each rest by the lean of its normal: (count, slipping).
    let mut lean = BTreeMap::<&str, (usize, usize)>::new();
    for interface in &graph.interfaces {
        for &e in &interface.push {
            let y = graph.edges[e].normal.y.abs();
            let class = if y > 0.999 {
                "level"
            } else if y > 0.5 {
                "pitched"
            } else {
                "upright"
            };
            let entry = lean.entry(class).or_default();
            entry.0 += 1;
            entry.1 += usize::from(assessment.slipping.contains_key(&graph.joints[e]));
        }
    }
    println!("HOUSE RESTS by_lean(count, slipping)={lean:?}");
    let kernels = kind.equilibrium.designs.kernels();
    let largest = kernels
        .iter()
        .max_by_key(|k| k.factor.unknowns())
        .expect("the house has components");
    println!(
        "HOUSE MARGINS slipping_joints={} worst_tension_utilisation={tension:?} worst_shear_utilisation={shear:?} kernels={} kernel_factor_ops_total={} largest_kernel chunks={} unknowns={} entries={} factor_ops={} solve_ops={}",
        assessment.slipping.len(),
        kernels.len(),
        kernels.iter().map(|k| k.factor.ops).sum::<u64>(),
        largest.chunks.len(),
        largest.factor.unknowns(),
        largest.factor.entries(),
        largest.factor.ops,
        largest.factor.solve_ops(),
    );
    for _ in 0..3 {
        let changes = crate::construction::breakage::run_laws(
            &kind.layout.element_of,
            &mut live,
            &[],
            Vec::new(),
            Vec3::ZERO,
            STEP,
        );
        assert!(changes.failures.is_empty() && changes.groups.is_empty());
        assert_eq!(
            (changes.solves, live.assessment.work),
            (0, 0),
            "an owner at rest does no work"
        );
        assert!(!live.assessment.needs_tick());
    }
}

/// EVERY COMPONENT HOLDS ITS OWN WEIGHT AT CHUNK SCALE: at rest no bond of a shipped
/// construction's sets ([`Kernel::sets`]) passes its strength under its weight and what its
/// attachments hand it, judged on its design as a hole asks it; every event that asks a kernel
/// relies on it. MEASURED mutant: seams between elements handed over as loads of the rigid part
/// field crack the shipped hall's gable at rest (`.agents/scratch/hall-gable-at-rest-2026-12-12.md`).
#[test]
fn every_component_holds_its_own_weight_at_chunk_scale() {
    let (mut sets, mut spanning, mut frictional) = (0, 0, 0);
    for (id, kind) in &crate::construction::tests::shipped_library().kinds {
        let (structure, rest) = (&kind.structure, &kind.equilibrium);
        assert!(rest.initial_verdict.is_empty(), "{id}: its parts stand");
        let state = State::new(structure);
        let loads = rest.chunk_loads(structure, &rest.answer[..rest.graph.parts.len()], &[]);
        for set in Kernel::sets(structure, &state) {
            let component = &kind.asset.components[structure.component(set[0])];
            let design = (rest.designs.current(structure, &state, &set))
                .unwrap_or_else(|| panic!("{id}, {component}: a set as built has its design"));
            let on_set: Vec<_> = set.iter().map(|&c| loads[c]).collect();
            let hold = design.hold(structure, &on_set);
            assert!(
                hold.failures.is_empty(),
                "{id}, {component}: {:?}",
                hold.failures
            );
            for &(j, carried) in &hold.carried {
                let joint = &structure.joints[j];
                if joint.seam().is_none() {
                    continue; // A rest holds by friction already.
                }
                let (normal, area) = (
                    bondsolve::joint_normal(structure, joint),
                    f64::from(joint.area),
                );
                let pull = carried.linear.dot(normal) / area;
                let shear = (carried.linear - normal * carried.linear.dot(normal)).length() / area;
                let [_, holds] =
                    bondsolve::JointStrength::of(None, bondsolve::pair_friction(structure, joint))
                        .limits((-pull).max(0.0));
                frictional += usize::from(pull > 0.0 || shear > holds);
            }
            sets += 1;
            spanning += usize::from(
                set.iter()
                    .any(|&c| structure.part_of[c] != structure.part_of[set[0]]),
            );
        }
    }
    assert!(
        sets > 0 && spanning > 0 && frictional > 0,
        "fixture: {sets} sets, {spanning} across an element line, {frictional} bonds a cracked \
         one would not hold"
    );
}

/// AN ELEMENT LINE CHANGES NO KERNEL VERDICT. A fixture wall baked as one element, and as two
/// elements of one component parted along its bond, is one set either way, with the same
/// chunks, seams and anchors: every seam's preload is the same, bit for bit, and so is the hole
/// a brick beside the line leaves. The part law alone, element-scale by design, reads the line,
/// so a landing that breaks a line joint at both levels breaks it once, by the part law's
/// verdict, and judges every other joint as on the whole wall. Relied on by every asker of the
/// kernel (holes, landing, the preload): a crack is judged across a component's joints, with no
/// generator line in the way. Mutants: a set split at an element line; a seam between elements
/// handed over as a load of the part field; a line joint judged twice, or by the kernel.
#[test]
fn an_element_line_changes_no_kernel_verdict() {
    compute_pool();
    // Fixture: a no-tension running-bond wall, parted where its lowest course's third brick ends;
    // the hole is that brick.
    let (whole, layout) = wall(6, 6, seam(0.0, 0.0));
    let hole = 2;
    let line = layout[hole].2;
    let mut split = whole.clone();
    split.part_of = (layout.iter())
        .map(|&(_, x0, x1)| usize::from((x0 + x1) / 2.0 > line))
        .collect();
    split.component_of = vec![0, 0].into();
    let verdict = |structure: &Structure| {
        let mut rest = Assessment::at_rest(structure);
        let mut state = State::new(structure);
        let preload = Gravity::default().get(structure, &state, &rest).to_vec();
        state.fate[hole] = super::super::Fate::Dust;
        let failures = rest.holes(structure, &mut state, &[hole], &[]);
        (rest.graph.parts.len(), preload, failures)
    };
    let (one, two) = (verdict(&whole), verdict(&split));
    assert_eq!(
        (one.0, two.0),
        (1, 2),
        "fixture: the part law reads the line"
    );
    assert!(!one.2.is_empty(), "fixture: the hole cracks a seam");
    for (j, joint) in whole.joints.iter().enumerate() {
        if matches!(joint.b, Side::Chunk(_)) {
            assert_eq!(one.1[j], two.1[j], "seam {j}'s preload");
        }
    }
    assert_eq!(one.2, two.2, "the hole's verdict");
    // The wall released, its ground joints parted, and pulled at one end; a third wall, two
    // components parted at the line, leaves the line to the part law alone.
    let mut apart = split.clone();
    apart.component_of = vec![0, 1].into();
    let landed = |structure: &Structure| {
        let mut state = State::new(structure);
        for (j, joint) in structure.joints.iter().enumerate() {
            if joint.b == Side::Ground {
                state.cracked[j] = true;
                state.separated[j] = true;
            }
        }
        // Fixture pull, N: any force cracks a zero-strength seam it loads.
        let pull = press(0, structure.chunks[0].centroid, Vec3::NEG_X * 1e4);
        let whole = ChunkGroup::new((0..structure.chunks.len()).collect());
        let bare = Designs::default();
        Assessment::landing(&bare, structure, &mut state, &[pull], &[], &[(whole, 0.0)]).failures
    };
    let on_line = |j: usize| match split.joints[j].b {
        Side::Chunk(b) => split.part_of[split.joints[j].a] != split.part_of[b],
        Side::Ground => false,
    };
    let of = |failures: &[Failure], line: bool| -> Vec<Failure> {
        (failures.iter())
            .filter(|failure| on_line(failure.joint) == line)
            .cloned()
            .collect()
    };
    let (kernel, part_law, both) = (landed(&whole), landed(&apart), landed(&split));
    let line_by_part_law = of(&part_law, true);
    assert!(
        (of(&kernel, true).iter()).any(|k| line_by_part_law.iter().any(|p| p.joint == k.joint)),
        "fixture: a line joint breaks at both levels"
    );
    let joints: std::collections::BTreeSet<_> = both.iter().map(|failure| failure.joint).collect();
    assert_eq!(joints.len(), both.len(), "each joint breaks once");
    assert_eq!(
        of(&both, true),
        line_by_part_law,
        "the part law's verdict on the line"
    );
    assert_eq!(of(&both, false), of(&kernel, false), "the kernel's off it");
}

/// A FIXTURE PRESS ON THE UNIT HOUSE ENDS ITS CASCADE WITH A FINITE FIELD. A 1 MN press pushes
/// the highest chunk of the first part standing on the ground horizontally, through the game's own
/// law pass (`run_laws`), which releases each unsupported group; [`settle`] asserts that it comes
/// to rest with a finite field. What fails is printed for the report: an observation, since every
/// house part is held by several interfaces, so its capacity has no closed form to bracket.
#[test]
fn a_fixture_press_on_the_house_comes_to_rest_with_a_finite_field() {
    let library = shipped("house_1");
    let kind = library.get("house_1").expect("the library holds the house");
    let graph = &kind.equilibrium.graph;
    let free = |p: usize| !graph.parts[p].node.fixed;
    let base = graph
        .interfaces
        .iter()
        .find_map(|i| match i.b {
            None => free(i.a).then_some(i.a),
            Some(b) => (free(i.a) != free(b)).then(|| if free(i.a) { i.a } else { b }),
        })
        .expect("the house stands parts on the ground");
    let height = |c: usize| kind.structure.chunks[c].centroid.y;
    let chunk = *graph.parts[base]
        .chunks
        .iter()
        .max_by(|&&a, &&b| height(a).total_cmp(&height(b)))
        .expect("a part holds chunks");
    let mut live = live_of(kind);
    let at = kind.structure.chunks[chunk].centroid;
    let (ticks, causes, released) = settle(&kind.layout.element_of, &mut live, |live| {
        [press(chunk, at, Vec3::X * 1.0e6)]
            .into_iter()
            .filter(|l| live.state.standing(l.chunk))
            .collect()
    });
    println!("HOUSE PRESS ticks={ticks} failures={causes:?} released_group_sizes={released:?}");
}

/// THE PLACED WORLD AT SPAWN: every construction the shipped map places, counted by design, with
/// each design's part graph and its compiled gravity verdict (observations for the lane report).
/// Invariant: each design's parts partition its chunks, and each free part carries six unknowns.
#[test]
fn the_shipped_map_census_at_spawn() {
    let manifest = crate::map::tests::shipped_manifest();
    let mut placed = BTreeMap::<&str, usize>::new();
    for instance in &manifest.instances {
        if let crate::map::Prototype::Construction { asset } =
            &manifest.prototypes[&instance.prototype]
        {
            *placed.entry(asset.as_str()).or_default() += 1;
        } // A block prototype is no construction.
    }
    let mut failing = 0;
    for (id, count) in &placed {
        let kind = manifest
            .constructions
            .get(id)
            .expect("the map's library holds every placed design");
        let at_rest = &kind.equilibrium;
        println!(
            "CENSUS {id} placed={count} parts={} interfaces={} unknowns={} factor_entries={} initial_failures={} released={}",
            at_rest.graph.parts.len(),
            at_rest.graph.interfaces.len(),
            at_rest.factor.unknowns(),
            at_rest.factor.entries(),
            at_rest.initial_verdict.len(),
            at_rest.support.len(),
        );
        failing += count * (at_rest.initial_verdict.len() + at_rest.support.len());
        let mut chunks: Vec<_> = at_rest
            .graph
            .parts
            .iter()
            .flat_map(|p| p.chunks.iter().copied())
            .collect();
        chunks.sort_unstable();
        assert!(chunks.iter().copied().eq(0..kind.structure.chunks.len()));
        assert_eq!(
            at_rest.factor.unknowns(),
            6 * at_rest.graph.nodes.iter().filter(|n| !n.fixed).count()
        );
    }
    println!("CENSUS placements={placed:?} joint_failures_at_spawn={failing}");
}

/// The game's environment destruction: cut preloads include seams and the loads an attachment
/// hands in from another component, read from the owner's own gravity column. Each re-solve the
/// structure law makes after removal, a crack or a separation refreshes the owner's cache; a read
/// before it lags one stage, as [`Gravity`] declares.
#[test]
fn gravity_preloads_cover_internal_joints_and_refresh_after_structure_changes() {
    compute_pool();
    // Fixture: three unit-mass cubes, the bottom two one bonded element, the top another, each its
    // own component.
    let mut chunks: Vec<_> = (0..3).map(|y| cube(Vec3::Y * y as f32, 1.0)).collect();
    for chunk in &mut chunks {
        chunk.mass = 1.0;
    }
    let bond = Bond::Bonded(seam(1e6, 1e6));
    let structure = structure(
        chunks,
        vec![0, 0, 1],
        vec![
            joint(1, Side::Chunk(0), Vec3::Y * 0.5, Vec3::Y, 1.0, bond),
            joint(2, Side::Chunk(1), Vec3::Y * 1.5, Vec3::Y, 1.0, bond),
            joint(0, Side::Ground, Vec3::NEG_Y * 0.5, Vec3::Y, 1.0, bond),
        ],
    );
    let mut state = State::new(&structure);
    let mut live = Assessment::at_rest(&structure);
    let mut gravity = Gravity::default();
    let mut check = |state: &mut State, solve: bool, masses: [f64; 3]| {
        if solve {
            live.advance(&structure, state, &[], Vec3::ZERO, 1.0, true);
        }
        let actual = gravity.get(&structure, state, &live);
        for (&actual, mass) in actual.iter().zip(masses) {
            close(actual, -mass * g(), "weight carried by joint");
        }
    };
    check(&mut state, true, [2.0, 1.0, 3.0]);
    check(&mut state, true, [2.0, 1.0, 3.0]);
    state.fate[2] = super::super::Fate::Dust;
    // The attachment and the ground read the last solved field, where chunk 2 still stands; the
    // seam carries its set's standing chunk and that attachment's load.
    check(&mut state, false, [2.0, 1.0, 3.0]);
    check(&mut state, true, [1.0, 0.0, 2.0]);
    state.cracked[0] = true;
    check(&mut state, true, [1.0, 0.0, 2.0]);
    state.separated[0] = true;
    check(&mut state, true, [0.0, 0.0, 1.0]);
}

/// The game's environment destruction: a first touch must not scan the owner's whole graph
/// or refactor a design kernel for every grounded singleton. Counts expose the quadratic form.
#[test]
fn grounded_singletons_prepare_preload_with_linear_joint_visits() {
    // Fixture: 2048 unit-mass grounded cubes, each its own part, joined in a horizontal chain.
    let count = 2048;
    let chunks = (0..count)
        .map(|x| {
            let mut chunk = cube(Vec3::X * x as f32, 1.0);
            chunk.mass = 1.0;
            chunk
        })
        .collect();
    let bond = Bond::Bonded(seam(1e9, 1e9));
    let mut joints = Vec::new();
    for c in 0..count {
        joints.push(joint(
            c,
            Side::Ground,
            Vec3::X * c as f32 - Vec3::Y * 0.5,
            Vec3::Y,
            1.0,
            bond,
        ));
        if c + 1 < count {
            joints.push(joint(
                c,
                Side::Chunk(c + 1),
                Vec3::X * (c as f32 + 0.5),
                Vec3::NEG_X,
                1.0,
                bond,
            ));
        }
    }
    let structure = structure(chunks, (0..count).collect(), joints);
    let state = State::new(&structure);
    compute_pool();
    let design = Assessment::at_rest(&structure);
    assert_eq!(design.designs.kernels().len(), count);
    let mut gravity = Gravity::default();
    let field = gravity.get(&structure, &state, &design);
    for c in 0..count {
        close(
            field[2 * c],
            -g(),
            "each ground carries its singleton's weight",
        );
    }
    println!("MEASURED grounded singleton preload: {:?}", gravity.work);
    // DERIVED traversal bound: one interface pass, two incidence visits per joint,
    // and at most two endpoint-local kernel visits. No intact design kernel is refactored.
    assert!(
        gravity.work.boundary_visits + gravity.work.kernel_visits
            <= 5 * (count + structure.joints.len()),
        "{:?}",
        gravity.work
    );
    assert_eq!(gravity.work.builds, 0);
    assert_eq!(gravity.work.reused, count);
    // An interface crack changes no singleton's kernel stiffness.
    let mut changed = state.clone();
    changed.cracked[1] = true;
    gravity.get(&structure, &changed, &design);
    assert_eq!(gravity.work.builds, 0);
    assert_eq!(gravity.work.reused, count);
    // A cracked ground anchor does change its own kernel, without refactoring its neighbours.
    changed.cracked[0] = true;
    gravity.get(&structure, &changed, &design);
    assert_eq!(gravity.work.builds, 1);
    assert_eq!(gravity.work.reused, count - 1);
    println!("MEASURED changed singleton preload: {:?}", gravity.work);
}

/// The game's environment destruction needs fresh coefficients when a contact changes stiffness,
/// even while its sparse pattern is reused. A changed fixed set must rebuild the pattern.
#[test]
fn a_reused_pattern_reassembles_stiffness_and_tracks_anchors() {
    // Fixture: one unit cube bonded to the ground, then twice the normal stiffness.
    let structure = structure(
        vec![cube(Vec3::ZERO, 1.0)],
        vec![0],
        vec![joint(
            0,
            Side::Ground,
            Vec3::NEG_Y * 0.5,
            Vec3::Y,
            1.0,
            Bond::Bonded(seam(1e9, 1e9)),
        )],
    );
    let state = State::new(&structure);
    let mut graph = Graph::of(&structure, &state, &BTreeMap::new());
    let mut factor = Factor::default();
    let mut ordering = FactorPattern::default();
    let loads = [Wrench::at(DVec3::NEG_Y, DVec3::ZERO)];
    refactor_cold(&mut ordering, &mut factor, &graph.nodes, &graph.edges).unwrap();
    let before = factor.solve(&loads);
    graph.edges[0].normal_stiffness *= 2.0;
    refactor_cold(&mut ordering, &mut factor, &graph.nodes, &graph.edges).unwrap();
    let after = factor.solve(&loads);
    close(
        after[0].linear.y / before[0].linear.y,
        0.5,
        "inverse stiffness response ratio",
    );
    close(
        graph.edges[0].resultant(&graph.nodes, &after).linear.y,
        -1.0,
        "ground reaction",
    );
    assert_eq!(
        ordering.builds, 1,
        "unchanged adjacency reuses its ordering"
    );
    graph.nodes[0].fixed = true;
    refactor_cold(&mut ordering, &mut factor, &graph.nodes, &graph.edges).unwrap();
    assert_eq!(
        ordering.builds, 2,
        "a newly fixed node changes the ordering"
    );
    assert_eq!(
        factor.unknowns(),
        0,
        "a fixed node has no unknown coordinates"
    );
}

/// The game's environment destruction: a new interface between previously independent parts
/// changes sparse fill even when neither node's fixed state changes.
#[test]
fn a_new_interface_invalidates_the_factor_pattern() {
    // Fixture: two separately grounded cubes; then a bonded interface joins them.
    let bond = Bond::Bonded(seam(1e9, 1e9));
    let structure = structure(
        vec![cube(Vec3::ZERO, 1.0), cube(Vec3::X, 1.0)],
        vec![0, 1],
        vec![
            joint(0, Side::Ground, Vec3::NEG_Y * 0.5, Vec3::Y, 1.0, bond),
            joint(1, Side::Ground, Vec3::X - Vec3::Y * 0.5, Vec3::Y, 1.0, bond),
            joint(0, Side::Chunk(1), Vec3::X * 0.5, Vec3::NEG_X, 1.0, bond),
        ],
    );
    let state = State::new(&structure);
    let graph = Graph::of(&structure, &state, &BTreeMap::new());
    let mut ordering = FactorPattern::default();
    let mut factor = Factor::default();
    let loads = [Wrench::at(DVec3::NEG_Y, DVec3::ZERO), Wrench::default()];
    refactor_cold(&mut ordering, &mut factor, &graph.nodes, &graph.edges[..2]).unwrap();
    assert_eq!(
        factor.solve(&loads)[1],
        Wrench::default(),
        "no interface carries the other part's load"
    );
    refactor_cold(&mut ordering, &mut factor, &graph.nodes, &graph.edges).unwrap();
    let answer = factor.solve(&loads);
    assert_eq!(
        ordering.builds, 2,
        "changed free-node adjacency rebuilds the pattern"
    );
    assert!(
        answer[1].linear.y < 0.0,
        "the new interface shares the vertical load"
    );
    let ground: f64 = graph.edges[..2]
        .iter()
        .map(|edge| edge.resultant(&graph.nodes, &answer).linear.y)
        .sum();
    close(
        ground,
        -1.0,
        "the two ground reactions balance the applied load",
    );
}

/// Four fixture cubes on the x axis, 1 m apart, in two elements of two, each its own component:
/// the outer joints are seams, `inner` holding chunk 3 to chunk 2, and the attachment across
/// x = 1.5 is unbreakable. Equal cube masses. Returns the structure and the joints' area.
fn free_chain(inner: Bond) -> (Structure, f32) {
    let (side, area) = (0.4_f32, 0.04_f32);
    let strong = Bond::Bonded(seam(1e12, 1e12));
    let at = |x: f32| Vec3::new(x, 0.0, 0.0);
    let chunks = (0..4).map(|i| cube(at(i as f32), side)).collect();
    let joints = vec![
        joint(1, Side::Chunk(0), at(0.5), Vec3::X, area, strong),
        joint(2, Side::Chunk(1), at(1.5), Vec3::X, area, strong),
        joint(3, Side::Chunk(2), at(2.5), Vec3::X, area, inner),
    ];
    (structure(chunks, vec![0, 0, 1, 1], joints), area)
}

/// A LANDING'S ATTACHMENTS HAND THEIR FORCE ON TO THE NEXT COMPONENT'S KERNEL. A free chain
/// pulled at one end accelerates as one body, so the joint before its last chunk carries that
/// chunk's share F/4 (DERIVED, equal masses), though no contact touches that component: without
/// the attachment's force on it, its kernel would judge an unloaded set. The law's cracks rely on
/// this to lie where the force runs.
#[test]
fn a_landing_force_reaches_the_part_it_does_not_touch() {
    compute_pool();
    let pull = 4e6_f32;
    let breaks = |margin: f32| {
        let area = free_chain(Bond::Resting).1;
        let strength = pull / 4.0 / area * margin;
        let (structure, _) = free_chain(Bond::Bonded(seam(strength, 1e12)));
        let design = Assessment::at_rest(&structure).designs;
        let mut state = State::new(&structure);
        let load = press(0, Vec3::ZERO, Vec3::NEG_X * pull);
        let whole = ChunkGroup::new(vec![0, 1, 2, 3]);
        // Held, not struck: no energy bounds it.
        Assessment::landing(
            &design,
            &structure,
            &mut state,
            &[load],
            &[],
            &[(whole, 0.0)],
        )
        .failures
        .iter()
        .any(|failure| failure.joint == 2 && matches!(failure.cause, Cause::Tension))
    };
    assert!(breaks(0.99), "past the carried F/4 the far joint cracks");
    assert!(!breaks(1.01), "the far joint carries F/4 and no more");
}

/// A BLOW STORES IN A PIECE'S JOINTS NO MORE THAN IT DELIVERED. The free chain pulled at one end
/// by a knock: its joints carry 3F/4, F/2 and F/4 (DERIVED, equal masses) and store
/// `U₁ = Σ N² / 2k`, each once, whether its element line is an attachment (the part graph's) or a
/// seam (a kernel's); a mutant that counts the seam at both levels stores more. Delivered a quarter
/// of that, the knock acts at half its force, so its last joint cracks just under F/8 and holds
/// just over; delivered more than it, it acts whole.
#[test]
fn a_knock_stores_no_more_than_its_blow_delivered() {
    compute_pool();
    let pull = 4e6_f32;
    let whole = || ChunkGroup::new(vec![0, 1, 2, 3]);
    let knock = press(0, Vec3::ZERO, Vec3::NEG_X * pull);
    for components in [vec![0, 1], vec![0, 0]] {
        let landed = |strength: f32, delivered: f64| {
            let (mut structure, _) = free_chain(Bond::Bonded(seam(strength, 1e12)));
            structure.component_of = components.clone().into();
            let design = Assessment::at_rest(&structure).designs;
            let mut state = State::new(&structure);
            let pass = Assessment::landing(
                &design,
                &structure,
                &mut state,
                &[],
                &[knock],
                &[(whole(), delivered)],
            );
            let cracked = (pass.failures.iter())
                .any(|failure| failure.joint == 2 && matches!(failure.cause, Cause::Tension));
            (pass.held[0], cracked)
        };
        let (structure, area) = free_chain(Bond::Bonded(seam(1e12, 1e12)));
        let stored: f64 = [0.75, 0.5, 0.25]
            .into_iter()
            .enumerate()
            .map(|(j, share)| {
                let stiffness =
                    bondsolve::joint_edge(&structure, j, 1, Some(0), false).normal_stiffness;
                (share * f64::from(pull)).powi(2) / (2.0 * stiffness)
            })
            .sum();
        let last = pull / 4.0 / area;
        for (delivered, share) in [(stored / 4.0, 0.5_f32), (2.0 * stored, 1.0)] {
            let (held, breaks) = landed(share * last * 0.99, delivered);
            assert!(
                (held.stored / stored - 1.0).abs() < 1e-6,
                "{components:?}: stores {} J of {stored} J",
                held.stored
            );
            assert!((held.share - f64::from(share)).abs() < 1e-6);
            assert!(
                breaks,
                "{components:?}: past its share the far joint cracks"
            );
            let (_, breaks) = landed(share * last * 1.01, delivered);
            assert!(
                !breaks,
                "{components:?}: the far joint carries its share only"
            );
        }
    }
}

/// A PRESS IS HELD WHOLE, WHATEVER THE BLOW DELIVERED: a slow push reads the static answer. The
/// chain's end pull, held, cracks the far joint at F/4 beside a knock whose blow delivered nothing;
/// a mutant that scales the presses with the knocks holds it.
#[test]
fn a_press_is_no_part_of_the_blows_bound() {
    compute_pool();
    let pull = 4e6_f32;
    let (area, whole) = (
        free_chain(Bond::Resting).1,
        ChunkGroup::new(vec![0, 1, 2, 3]),
    );
    let (structure, _) = free_chain(Bond::Bonded(seam(pull / 4.0 / area * 0.99, 1e12)));
    let design = Assessment::at_rest(&structure).designs;
    let load = press(0, Vec3::ZERO, Vec3::NEG_X * pull);
    let breaks = |presses: &[Load], knocks: &[Load]| {
        let mut state = State::new(&structure);
        let bounds = [(whole.clone(), 0.0)];
        !Assessment::landing(&design, &structure, &mut state, presses, knocks, &bounds)
            .failures
            .is_empty()
    };
    assert!(breaks(&[load], &[load]), "the press acts whole");
    assert!(!breaks(&[], &[load]), "the knock acts not at all");
}

/// A PARTING COSTS NOTHING, A CRACK COSTS ITS FRACTURE WORK. A landing that dissipated no energy
/// still lets a rest open under a pull, since no seam is broken there, and pays for no bond,
/// however overloaded. The energy conservation of the crumble law relies on the split.
#[test]
fn a_landing_with_no_energy_parts_a_rest_and_cracks_no_bond() {
    compute_pool();
    let (side, area) = (0.4_f32, 0.04_f32);
    let at = |x: f32| Vec3::new(x, 0.0, 0.0);
    let bond = Bond::Bonded(seam(1.0, 1e12));
    let structure = structure(
        (0..3).map(|i| cube(at(i as f32), side)).collect(),
        vec![0, 1, 2],
        vec![
            joint(1, Side::Chunk(0), at(0.5), Vec3::X, area, Bond::Resting),
            joint(2, Side::Chunk(1), at(1.5), Vec3::X, area, bond),
        ],
    );
    let design = Assessment::at_rest(&structure).designs;
    let touch = |chunk: usize, force: Vec3| crate::debris::crumble::Touch {
        chunk,
        at: structure.chunks[chunk].centroid,
        force,
    };
    let landed = crate::debris::crumble::crumble(
        &structure,
        &State::new(&structure),
        &design,
        &ChunkGroup::new(vec![0, 1, 2]),
        &crate::debris::crumble::Blow {
            presses: vec![touch(0, Vec3::NEG_X * 1e6), touch(2, Vec3::X * 1e6)],
            ..Default::default()
        },
    );
    assert_eq!(landed.separated, vec![0], "the rest opens for free");
    assert!(landed.cracked.is_empty(), "no energy pays for a bond");
    assert_eq!(landed.spent, 0.0);
    assert_eq!(landed.fragments, vec![vec![0], vec![1, 2]]);
}

/// A DESIGN KERNEL ANSWERS ONLY FOR THE SET IT WAS FACTORED ON. Its stiffness holds every joint
/// as designed, so a landing reusing it past a crack, a parting or another chunk set would judge
/// a joint on stiffness that joint no longer has.
#[test]
fn a_design_kernel_is_current_only_on_its_own_intact_chunks() {
    let (structure, _) = free_chain(Bond::Bonded(seam(1e12, 1e12)));
    let pristine = State::new(&structure);
    let design = Kernel::of(&structure, &pristine, &[0, 1], &StiffnessCache::default()).0;
    assert!(design.current(&structure, &pristine, &[0, 1]));
    assert!(!design.current(&structure, &pristine, &[2, 3]));
    let mut cracked = pristine.clone();
    cracked.cracked[0] = true;
    assert!(!design.current(&structure, &cracked, &[0, 1]));
    let mut parted = pristine;
    parted.separated[0] = true;
    assert!(!design.current(&structure, &parted, &[0, 1]));
}

/// The game's scenery recorder needs every factor entry, including failed attempts, while sparse
/// ordering is counted only when rebuilt, and the operations of factorizations that pass apart
/// from those that fail. A singular second pivot exercises partial numeric work.
#[test]
fn factor_counts_include_failure_and_distinguish_reused_ordering() {
    use crate::cost::stages::Stages;
    // Fixture: one cube grounded at a face, then stiffness only along X, so the Y pivot is a
    // mechanism.
    let structure = structure(
        vec![cube(Vec3::ZERO, 1.0)],
        vec![0],
        vec![joint(
            0,
            Side::Ground,
            Vec3::NEG_X * 0.5,
            Vec3::X,
            1.0,
            Bond::Bonded(seam(1e9, 1e9)),
        )],
    );
    let graph = Graph::of(&structure, &State::new(&structure), &BTreeMap::new());
    let stages = Stages::default();
    let passed = record_factors(Some(&stages), || {
        let passed = factor_cold(&graph.nodes, &graph.edges).unwrap().ops;
        let mut factor = Factor::default();
        let mut pattern = FactorPattern::default();
        refactor_cold(&mut pattern, &mut factor, &graph.nodes, &graph.edges).unwrap();
        refactor_cold(&mut pattern, &mut factor, &graph.nodes, &graph.edges).unwrap();
        let mut edge = graph.edges[0].clone();
        edge.shear_stiffness = 0.0;
        let (failed, mechanisms) = *factor_cold(&graph.nodes, &[edge]).unwrap_err();
        failed.mode(mechanisms[0].column);
        passed
    });
    // Outside the owner scope, factors do not contribute to a recorder from an earlier task.
    factor_cold(&graph.nodes, &graph.edges).unwrap();
    let counts = serde_json::to_value(stages.take_counts()).unwrap();
    assert_eq!(counts["factor_attempts"], 4);
    assert_eq!(counts["factor_new_calls"], 2);
    assert_eq!(counts["factor_failures"], 1);
    assert_eq!(counts["factor_ordering_builds"], 3);
    // Three factorizations of one graph pass, each with the same operations.
    assert_eq!(counts["factor_ops"], 3 * passed);
    // DERIVED, the fixture's elimination to its last column: the first (x) passes, 6 rows; the
    // Y, Z and X-rotation pivots fall and are held, the two bending rotations pass (2 + 1 rows),
    // and each column updates its rows from every column before it (4 operations per row). The
    // free motion then back-substitutes through the one column before the first fallen pivot.
    assert_eq!(
        counts["factor_failed_ops"],
        6 + 2 + 1 + 4 * (5 + 8 + 9 + 8 + 5) + 5 * 2 + 1
    );
}

/// Fixture: two unit cubes of one element, one bonded seam between them, nothing anchoring them.
fn free_pair() -> Structure {
    structure(
        vec![cube(Vec3::ZERO, 1.0), cube(Vec3::X, 1.0)],
        vec![0, 0],
        vec![joint(
            0,
            Side::Chunk(1),
            Vec3::X * 0.5,
            Vec3::X,
            1.0,
            Bond::Bonded(seam(1e9, 1e9)),
        )],
    )
}

/// A CRACK KEEPS ITS SET, A PARTING SPLITS IT ([`Kernel::sets`]). A cracked seam stays a push-only
/// edge of its set, a contact ([`Contacts`]), so the kernel judges what a crack leaves across it;
/// only a separated seam divides a set. Relied on by every asker of the kernel and by the design reuse, whose sets are
/// these. Mutants: sets joined by intact bonds alone; a parting that keeps the set.
#[test]
fn a_crack_keeps_its_set_and_a_parting_splits_it() {
    let structure = free_pair();
    let mut state = State::new(&structure);
    state.cracked[0] = true;
    assert_eq!(
        Kernel::sets(&structure, &state),
        [vec![0, 1]],
        "a crack keeps one set"
    );
    state.separated[0] = true;
    assert_eq!(
        Kernel::sets(&structure, &state),
        [vec![0], vec![1]],
        "a parting splits it"
    );
}

/// A CRACKED SEAM IN A SET IS A CONTACT, judged by the part law's contact law ([`Contacts`]): it
/// carries a press's shear up to Coulomb friction on its compression, and its moment while the
/// pressure centre stays on its face. A block on a cracked bed joint over the soil slides past
/// `μ W` on a full face, and tips past `W r / h` on a disk of radius `r` too small for it, the
/// press `h` above the joint (DERIVED); hung on a vertical cracked seam, nothing presses it, so
/// its own weight opens it. Relied on by every asker of the kernel: a cracked seam holds no more
/// at chunk scale than the part law lets the same face hold. Mutants: a pressed cracked seam that
/// sticks; a tip never read.
#[test]
fn a_cracked_seam_in_a_set_holds_to_its_friction_and_its_face() {
    let side = 0.4_f32;
    let block = cube(Vec3::Y * side / 2.0, side);
    // The block on a cracked seam to a soil cube: its set is the block alone.
    let kernel_on = |soil: Chunk, at: Vec3, normal: Vec3, area: f32| {
        let cracked = joint(
            1,
            Side::Chunk(0),
            at,
            normal,
            area,
            Bond::Bonded(brick().seam),
        );
        let structure =
            structure(vec![soil, block], vec![0, 0], vec![cracked]).burying(&[true, false]);
        let mut state = State::new(&structure);
        state.cracked[0] = true;
        let kernel = Kernel::of(&structure, &state, &[1], &StiffnessCache::default()).0;
        (structure, kernel)
    };
    let below = cube(Vec3::NEG_Y * side / 2.0, side);
    let weight = f64::from(block.mass) * g();
    let lever = f64::from(side) / 2.0;
    for (area, cause) in [(side * side, Cause::Slide), (0.0016, Cause::Tip)] {
        let (structure, kernel) = kernel_on(below, Vec3::ZERO, Vec3::Y, area);
        let mu = bondsolve::pair_friction(&structure, &structure.joints[0]);
        // The circular fixture face has a corner on the press's line at its radius.
        let radius = (f64::from(area) / std::f64::consts::PI).sqrt();
        let (slides, tips) = (mu * weight, weight * radius / lever);
        assert_eq!(
            slides < tips,
            cause == Cause::Slide,
            "premise: a {area} m² face {cause:?}s first"
        );
        for (factor, fails) in [(0.98, false), (1.02, true)] {
            let press = Wrench {
                linear: DVec3::X * (slides.min(tips) * factor),
                angular: DVec3::ZERO,
            };
            let hold = kernel.hold(&structure, &[press]);
            let failed: Vec<_> = hold.failures.iter().map(|f| (f.joint, f.cause)).collect();
            let expected = if fails { vec![(0, cause)] } else { Vec::new() };
            assert_eq!(
                failed, expected,
                "a {area} m² face at {factor} of its limit"
            );
            assert_eq!(hold.separated == [0], fails, "a {area} m² face at {factor}");
        }
    }
    let beside = cube(Vec3::new(-side, side / 2.0, 0.0), side);
    let (structure, kernel) = kernel_on(
        beside,
        Vec3::new(-side / 2.0, side / 2.0, 0.0),
        Vec3::X,
        side * side,
    );
    let hold = kernel.hold(&structure, &[Wrench::default()]);
    let failed: Vec<_> = hold.failures.iter().map(|f| (f.joint, f.cause)).collect();
    assert_eq!(failed, [(0, Cause::Tip)], "a block hung on a cracked seam");
}

/// A REST THAT SLIPS IN A SET CARRIES ITS FRICTION AND HANDS THE EXCESS ON, as at part scale
/// ([`slope_carries`]), so nothing parts. Relied on by every asker of the kernel: a slip moves
/// load, and parts only what nothing else holds. Mutants: a slip that parts its joint; a slipping
/// rest that keeps its shear stiffness.
#[test]
fn a_slipping_rest_in_a_set_carries_its_friction_and_hands_the_excess_on() {
    let probe = sloped_block(0.0);
    let mu = bondsolve::pair_friction(&probe, &probe.joints[0]);
    for theta in [0.8 * mu.atan(), 1.2 * mu.atan()] {
        let structure = sloped_block(theta);
        let state = State::new(&structure);
        let kernel = Kernel::of(&structure, &state, &[0], &StiffnessCache::default()).0;
        let hold = kernel.hold(&structure, &[Wrench::default()]);
        assert!(hold.failures.is_empty(), "θ = {theta}: {:?}", hold.failures);
        let carried = |joint: usize| {
            (hold.carried.iter())
                .find(|&&(j, _)| j == joint)
                .expect("each joint keeps bearing")
                .1
        };
        slope_carries(&structure, theta, carried(0), carried(1));
    }
}

/// A FACE THE PRELOAD'S SETTLE OPENS CARRIES NO PRELOAD. A block on a cracked bed seam whose
/// small patch lies off the block's centroid tips under its own weight at chunk scale, while the
/// part field's stuck interface still presses the seam. Relied on by the plug law, which reads a
/// seam's preload compression as friction (`bound::Standing`). Mutant: an opened face keeping the
/// part field's preload.
#[test]
fn a_face_the_preload_opens_carries_no_preload() {
    compute_pool();
    let side = 0.4_f32;
    let bond = Bond::Bonded(brick().seam);
    // Fixture: a base cube bonded to the ground, and a block on it by a 0.0016 m² patch 0.15 m off
    // the block's centroid.
    let structure = structure(
        vec![
            cube(Vec3::Y * side / 2.0, side),
            cube(Vec3::Y * side * 1.5, side),
        ],
        vec![0, 0],
        vec![
            joint(0, Side::Ground, Vec3::ZERO, Vec3::Y, side * side, bond),
            joint(
                1,
                Side::Chunk(0),
                Vec3::new(0.15, side, 0.0),
                Vec3::Y,
                0.0016,
                bond,
            ),
        ],
    );
    let mut state = State::new(&structure);
    state.cracked[1] = true;
    let mut assessment = Assessment::default();
    assessment.rebuild(&structure, &mut state);
    let kernel = Kernel::of(&structure, &state, &[0, 1], &StiffnessCache::default()).0;
    let hold = kernel.hold(&structure, &[Wrench::default(); 2]);
    let opened: Vec<_> = hold.failures.iter().map(|f| (f.joint, f.cause)).collect();
    assert_eq!(opened, [(1, Cause::Tip)], "premise: the seam's face tips");
    let preload = Gravity::default().get(&structure, &state, &assessment)[1];
    assert_eq!(preload, 0.0, "an open face carries no preload");
}

/// The game's scenery recorder counts kernel input chunks once, while retries count as fresh
/// factors. The input count is independent of the factor's coordinate count: the free pair's
/// first chunk is its gauge.
#[test]
fn kernel_counts_name_the_input_population_once() {
    use crate::cost::stages::Stages;
    let structure = free_pair();
    let stages = Stages::default();
    record_factors(Some(&stages), || {
        Kernel::of(
            &structure,
            &State::new(&structure),
            &[0, 1],
            &StiffnessCache::default(),
        );
    });
    let counts = serde_json::to_value(stages.take_counts()).unwrap();
    assert_eq!(counts["kernel_of_calls"], 1);
    assert_eq!(counts["kernel_of_chunks"], 2);
    assert_eq!(counts["factor_new_calls"], 1);
    assert_eq!(counts["factor_attempts"], 1);
    assert_eq!(counts["factor_failures"], 0);
}

/// Fixture: four cubes stacked on the ground, the lower two one bonded element, each joint of its
/// own square area: three parts, whose three edges (one to the ground, one a rest) all differ.
fn stack() -> Structure {
    let bond = Bond::Bonded(seam(1e9, 1e9));
    let at = |y: f32| Vec3::new(0.0, y, 0.0);
    let chunks = vec![
        cube(at(0.5), 1.0),
        cube(at(1.4), 0.8),
        cube(at(2.1), 0.6),
        cube(at(2.6), 0.4),
    ];
    let joints = vec![
        joint(0, Side::Ground, at(0.0), Vec3::Y, 0.81, bond),
        joint(1, Side::Chunk(0), at(1.0), Vec3::Y, 0.49, bond),
        joint(2, Side::Chunk(1), at(1.8), Vec3::Y, 0.25, bond),
        joint(3, Side::Chunk(2), at(2.4), Vec3::Y, 0.1225, Bond::Resting),
    ];
    structure(chunks, vec![0, 0, 1, 2], joints)
}

/// Fixture: [`stack`] with each joint's patch a square face of its area, as baked contacts are.
fn faced_stack() -> Structure {
    let mut structure = stack();
    let patches = (structure.joints.iter())
        .map(|joint| {
            let half = joint.area.sqrt() / 2.0;
            let face = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, z)| joint.centroid + Vec3::new(x, 0.0, z) * half);
            bondsolve::Patch::face(joint, &face).expect("a square face of its joint's area")
        })
        .collect();
    structure.geometry = bondsolve::Geometry::Faces(patches);
    structure
}

/// A factorization's outcome, and its factor's pattern, coefficients as bits (`L`'s, then
/// `U`'s), and operations.
type FactorBits = (
    Result<(), Vec<Mechanism>>,
    Vec<Option<usize>>,
    Fronts,
    Vec<u64>,
    u64,
);

/// One factorization of `edges`, `joints` naming each one's joint, between `nodes`, through
/// `cache`, which keeps what it computed under `state`. Returns the factorization, and the
/// stiffnesses the cache answered and those computed, as the cost recorder counts them.
fn through(
    cache: &mut StiffnessCache,
    structure: &Structure,
    state: &State,
    (nodes, edges, joints): (&[Node], &[Edge], &[usize]),
) -> (FactorBits, [u64; 2]) {
    let stages = crate::cost::stages::Stages::default();
    let mut factor = Factor::default();
    let outcome = record_factors(Some(&stages), || {
        let mut assembled = Assembled::default();
        let outcome = FactorPattern::default().refactor(
            &mut factor,
            nodes,
            edges,
            joints,
            cache,
            &mut assembled,
        );
        cache.keep([assembled], structure, state);
        outcome
    });
    let bits = (factor.lower.iter().chain(&factor.upper))
        .map(|v| v.to_bits())
        .collect();
    let counts = serde_json::to_value(stages.take_counts()).unwrap();
    let count = |name: &str| counts[name].as_u64().expect("a work count");
    (
        (
            outcome,
            factor.map.clone(),
            factor.fronts.clone(),
            bits,
            factor.ops,
        ),
        [
            count("edge_stiffness_reused"),
            count("edge_stiffness_computed"),
        ],
    )
}

/// Invariant: a factor assembled from kept edge stiffnesses is, bit for bit, the factor assembled
/// with none kept, and a stiffness is kept for exactly its whole argument: any one bit of an edge
/// or an end node changed, that edge's is computed again and only its. Relied on by every owner's
/// structure solve and preload (each result stays the one computing afresh gives), and by a law
/// that comes to read a field the stiffness does not read today. Mutants: the argument compared
/// without one field, a friction or a polygon rim among them (that field's change reused); floats
/// compared by `==` (a zero's sign change reused); polygon rims never equal (a kept face never
/// answers); a hit answering with another joint's stiffness (the factor differs). Fixture
/// structures: [`stack`] on disks, and [`faced_stack`] on faces with its rest slipping.
#[test]
fn a_kept_stiffness_answers_only_its_whole_argument() {
    let slip = Slip {
        force: DVec3::X,
        twist: DVec3::ZERO,
    };
    let bases = [
        (stack(), BTreeMap::new()),
        (faced_stack(), BTreeMap::from([(3, slip)])),
    ];
    for (base, (structure, slipping)) in bases.iter().enumerate() {
        let state = State::new(structure);
        let graph = Graph::of(structure, &state, slipping);
        if base == 1 {
            assert!(graph.edges.iter().all(|e| e.corners().len() == 4), "faces");
            assert!(graph.edges.iter().any(|e| e.friction.is_some()), "a slip");
        }
        let free = |e: &Edge, nodes: &[Node]| {
            [Some(e.a), e.b]
                .into_iter()
                .flatten()
                .any(|n| !nodes[n].fixed)
        };
        // Every one-field variant: its nodes and edges, and per edge whether the change reaches it.
        let mut variants: Vec<(String, Vec<Node>, Vec<Edge>, Vec<bool>)> = Vec::new();
        for (k, edge) in graph.edges.iter().enumerate() {
            for (field, apart) in edge.one_bit_apart() {
                let mut edges = graph.edges.clone();
                edges[k] = apart;
                let changed = (0..edges.len()).map(|e| e == k).collect();
                let name = format!("base {base} edge {k} {field}");
                variants.push((name, graph.nodes.clone(), edges, changed));
            }
        }
        for (n, &node) in graph.nodes.iter().enumerate() {
            let touching: Vec<bool> = (graph.edges.iter())
                .map(|e| e.a == n || e.b == Some(n))
                .collect();
            let mut variant = |field: String, node: Node| {
                let mut nodes = graph.nodes.clone();
                nodes[n] = node;
                let name = format!("base {base} node {n} {field}");
                variants.push((name, nodes, graph.edges.clone(), touching.clone()));
            };
            for (i, axis) in ["x", "y", "z"].into_iter().enumerate() {
                for (change, value) in bondsolve::bits_apart(node.centre[i]) {
                    let mut moved = node;
                    moved.centre[i] = value;
                    variant(format!("centre.{axis} {change}"), moved);
                }
            }
            let fixed = !node.fixed;
            variant("fixed".into(), Node { fixed, ..node });
        }
        let whole = (&graph.nodes[..], &graph.edges[..], &graph.joints[..]);
        for (name, nodes, edges, changed) in &variants {
            let variant = (&nodes[..], &edges[..], &graph.joints[..]);
            let assembled: Vec<_> = edges.iter().map(|e| free(e, nodes)).collect();
            let misses = (assembled.iter().zip(changed))
                .filter(|&(&assembled, &changed)| assembled && changed)
                .count() as u64;
            let edges = assembled.iter().filter(|&&a| a).count() as u64;
            let (cold, _) = through(&mut StiffnessCache::default(), structure, &state, variant);
            let mut warm = StiffnessCache::default();
            let _ = through(&mut warm, structure, &state, whole);
            let (factor, counts) = through(&mut warm, structure, &state, variant);
            assert_eq!(factor, cold, "{name}: the factor through kept stiffnesses");
            assert_eq!(counts, [edges - misses, misses], "{name}: [kept, computed]");
            let (factor, counts) = through(&mut warm, structure, &state, variant);
            assert_eq!(
                factor, cold,
                "{name}: the factor through its own stiffnesses"
            );
            assert_eq!(counts, [edges, 0], "{name}: [kept, computed]");
        }
    }
}

/// Invariant: a part graph rebuilt over a change takes a kept stiffness wherever its edge and end
/// nodes held, under whatever part numbers, assembles the factor that computing afresh does, and
/// the cache drops the stiffness of a joint that separated. Relied on by the owner's structure
/// solve, which renumbers its parts on every rebuild, and by the cache's bound (one stiffness per
/// bearing joint). Mutants: the argument compared with its node indices (the renumbered edge
/// computed again), a separated joint's stiffness kept, a hit answering with another joint's
/// stiffness. Fixture structure ([`stack`]).
#[test]
fn a_rebuilt_part_graph_reuses_what_held_and_drops_what_parted() {
    let structure = stack();
    let mut state = State::new(&structure);
    let mut cache = StiffnessCache::default();
    let rebuilt = |cache: &mut StiffnessCache, state: &State| {
        let graph = Graph::of(&structure, state, &BTreeMap::new());
        let parts = (&graph.nodes[..], &graph.edges[..], &graph.joints[..]);
        let (cold, _) = through(&mut StiffnessCache::default(), &structure, state, parts);
        let (warm, counts) = through(cache, &structure, state, parts);
        assert_eq!(warm, cold, "the factor through kept stiffnesses");
        counts
    };
    assert_eq!(rebuilt(&mut cache, &state), [0, 3]);
    // The lower element's bond cracks: it is two parts, and those above are renumbered. Only the
    // rest between the top two keeps its ends' centres.
    state.cracked[1] = true;
    assert_eq!(rebuilt(&mut cache, &state), [1, 3]);
    state.separated[3] = true;
    assert_eq!(rebuilt(&mut cache, &state), [3, 0]);
    assert_eq!(cache.joints(), [0, 1, 2], "the rest that parted is dropped");
}
