//! Pinning slice 1's fixtures (the game's track physics on loose building pieces, game state
//! only), kept out of the tree: fixture 1 here, fixtures 2 and 3 at [`chunk_probe`] and
//! [`heap_probe`]. Fixture 1, the parked piece: the tank rests on the flat card; its right
//! run's middle station marks where the piece goes; the hull is raised clear and the pieces are
//! laid. A crane holds the hull up by a force at its centre of mass alone, never more than its
//! weight and never down: a damped spring to a target height that holds while the scene settles,
//! then sinks at a creep. Once the supports take the hull, the target sinks away from it and the
//! crane's share of the weight falls to nothing, so the hull's own weight and suspension set every
//! press. When its spring alone would hold nothing (the target a weight's stretch below the hull,
//! so the supports carry the weight at rest), it lets go, and the tank parks for four seconds, kept awake
//! throughout so loose and fixed read alike. Cases, three nudged placements each (0, +0.5 and
//! -0.5 mm along world x and z):
//! (a) house_1's lightest timber, the board, laid across the run and held by one end, as the carry
//! probe lays it; (b) its half, quarter and eighth (same section and material, that share of its
//! length and mass); (c) the board on two of house_1's lightest brick chunks; (d) the board of (a)
//! as a static body on the same layers, for the lift; (e) (c) all static, the stack's control.
//!
//! Wire it as the report's "How to re-run" says, then:
//!
//! `scripts/serial-cargo test --lib --features dev_ui,bitprobe park_probe -- --ignored --nocapture`
//!
//! One `PARK {json}` line per tick: the phase, the hull's height, vertical speed and momentum,
//! pitch and roll, the belts' fastest speed, first touch (a station bears on a piece or a tank
//! collider overlaps one), and per piece its verdict (pinned, or freed under a station), the
//! stations' normal force on it, its centre, its speed, KL1's pose reading ([`kl1`]), the
//! vertical impulse it handed the hull through the support and the solver ([`into_hull`]), and
//! the tank's rows on it.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::track::contact::FreeLoads;
use crate::track::contact::pin::Pins;
use crate::track::sim::TrackDrive;

const THREADS: usize = 4;
const NUDGES_MM: [f32; 3] = [0.0, 0.5, -0.5];
/// FIXTURE: how far the hull is raised above its rest, past the tallest piece's top (m): clear of
/// every piece by more than the run's droop travel (printed).
const CLEAR_M: f32 = 0.30;
/// FIXTURE: the crane target's sinking speed (m/s).
const LOWER: f32 = 0.1;
/// FIXTURE: the crane spring's frequency against the hull's mass (Hz), critically damped.
const CRANE_HZ: f32 = 2.0;
/// FIXTURE: ticks the held scene settles before the hull is lowered.
const SETTLE_TICKS: usize = TICKS;
/// FIXTURE: ticks parked after the crane lets go, 4 s.
const PARK_TICKS: usize = 4 * TICKS;

#[derive(Clone, Copy, Debug)]
enum Case {
    /// (a), (b): a length of the board keeping this share of its length and mass, held by one end.
    Length(&'static str, f32),
    /// (c): the board on two bricks.
    OnBricks,
    /// (d): the board of (a), static.
    Fixed,
    /// (e): (c) all static, the stack's control.
    StackFixed,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::Length(name, _) => name,
            Self::OnBricks => "on bricks",
            Self::Fixed => "fixed",
            Self::StackFixed => "bricks fixed",
        }
    }
}

/// A chunk of a construction as the carry guard lays it: a box of the chunk's mass, volume and
/// friction, its thinnest and longest spans kept, lying on its largest face.
struct Laid {
    material: String,
    /// kg.
    mass: f32,
    friction: Friction,
    /// Full size (m): up, then its shorter and its longer side along the ground.
    height: f32,
    short: f32,
    long: f32,
}

impl Laid {
    /// The lightest chunk of each material `kind` bakes. A chunk's spans are read across its
    /// hull's faces (`fracture::Block`), exact for a box, a timber member's shape.
    fn lightest(kind: &crate::construction::ConstructionKind) -> Vec<Self> {
        use crate::construction::fracture::Block;
        let mut lightest = std::collections::BTreeMap::new();
        for chunk in &kind.asset.chunks {
            let kept = lightest.entry(chunk.material).or_insert(chunk);
            if chunk.mass_kg < kept.mass_kg {
                *kept = chunk;
            }
        }
        (lightest.into_values())
            .map(|chunk| {
                let block = Block::hull(chunk.hull.iter().map(|p| Vec3::from_array(*p)).collect())
                    .expect("a baked chunk bounds a solid");
                let spans = (block.planes.iter()).map(|&(n, _)| {
                    let along = || block.points.iter().map(move |p| p.dot(n));
                    along().fold(f32::NEG_INFINITY, f32::max)
                        - along().fold(f32::INFINITY, f32::min)
                });
                let thin = spans.clone().fold(f32::INFINITY, f32::min);
                let long = spans.fold(0.0, f32::max);
                let wide = chunk.volume_m3 / (thin * long);
                Self {
                    material: kind.asset.materials[usize::from(chunk.material)].clone(),
                    mass: chunk.mass_kg,
                    friction: kind.element_friction(usize::from(chunk.element)),
                    height: thin.min(wide),
                    short: thin.max(wide),
                    long,
                }
            })
            .collect()
    }
}

/// The ground-run station of `side` nearest the hull's middle at the resting tank's phase: the
/// point on the flat card under its centre, midway between the side's grip columns.
fn middle_station(bed: &Bed, side: Side) -> Vec3 {
    use crate::track::contact::forces::LinkRise;
    use crate::track::sim::TrackRise;
    let hull = bed.hull();
    let links = &(bed.app.world().get::<TrackRise>(bed.tank))
        .expect("a driving tank")
        .0[side.index()];
    let low = (links.iter().flat_map(|link| link.face))
        .map(|p| p.y)
        .fold(f32::INFINITY, f32::min);
    let middle = |link: &&LinkRise| ((link.face[0].x + link.face[1].x) / 2.0).abs();
    // Resolution: a ground-run face lies level to f32 round-off.
    let link = (links.iter())
        .filter(|link| link.face.iter().all(|p| (p.y - low).abs() < 1e-4))
        .min_by(|a, b| middle(a).total_cmp(&middle(b)))
        .expect("a resting side reads its ground run");
    let columns = bed.geom().grip_columns(side);
    let x = (columns[0].0 + columns[2].0) / 2.0;
    let z = (link.face[0].x + link.face[1].x) / 2.0;
    let under = hull.position + hull.rotation * Vec3::new(x, 0.0, z);
    Vec3::new(under.x, 0.0, under.z)
}

/// A box of `mass` (kg) and `friction` on the loose piece's layers, centre and full size (m): a
/// loose piece if `body` is dynamic, else that piece fixed.
fn spawn(
    bed: &mut Bed,
    center: Vec3,
    size: Vec3,
    (mass, friction): (f32, Friction),
    body: RigidBody,
) -> Entity {
    let shape = Cuboid::new(size.x, size.y, size.z);
    let mut piece = bed.app.world_mut().spawn((
        Transform::from_translation(center),
        Position(center),
        Rotation::default(),
        body,
        Collider::cuboid(size.x, size.y, size.z),
        Mass(mass),
        NoAutoMass,
        AngularInertia::from_shape(&shape, mass),
        NoAutoAngularInertia,
        CenterOfMass(Vec3::ZERO),
        NoAutoCenterOfMass,
        friction,
        crate::construction::breakage::piece_layers(),
    ));
    if body.is_dynamic() {
        piece.insert(crate::debris::DebrisPiece);
    }
    piece.id()
}

/// The colliders of `body`: its own, and those it holds as children, as a construction's piece
/// holds its shapes (`construction::breakage`). The contact graph pairs colliders, not bodies.
fn colliders_of(world: &World, body: Entity) -> Vec<Entity> {
    let mut colliders: Vec<Entity> = world
        .get::<RigidBodyColliders>(body)
        .map_or_else(Vec::new, |held| held.into_iter().collect());
    if world.get::<Collider>(body).is_some() && !colliders.contains(&body) {
        colliders.push(body);
    }
    colliders
}

/// Every listed body's pose before a step, the pose the step's narrow phase read its points at.
type Poses = Vec<(Entity, Vec3, Quat)>;

fn poses(world: &World, bodies: impl IntoIterator<Item = Entity>) -> Poses {
    (bodies.into_iter())
        .filter_map(|body| {
            let at = world.get::<Position>(body)?.0;
            Some((body, at, world.get::<Rotation>(body)?.0))
        })
        .collect()
}

/// KL1's pose reader, per piece after a step: each point it touches a support at (fixed matter, or
/// a pinned body whose centre lies lower: the pin's own chain; the tank and free neighbours left
/// out, since the pin holds a piece to its chain alone), moved with the piece over the step, past
/// the same point moved with the support. A pinned piece's axes are locked, so no row pushes it
/// out of an overlap: no travel is allowed. Returns the point of largest travel: the displacement
/// along the pair's normal and across it, its length, and the sink (m), with the support's body
/// (`None`: a collider with no body); `None` where no support is touched.
fn kl1_at(
    world: &World,
    piece: Entity,
    tank: Entity,
    before: &Poses,
) -> Option<([f32; 4], Option<Entity>)> {
    let graph = world.resource::<ContactGraph>();
    let pins = world.resource::<Pins>();
    // Where `body`'s material point at `p` (world, before the step) stands after it.
    let moved = |body: Option<Entity>, p: Vec3| -> Vec3 {
        let listed = body.and_then(|b| before.iter().find(|(e, ..)| *e == b));
        let Some(&(body, x0, q0)) = listed else {
            return p; // Fixed matter, or a body never listed: it does not move.
        };
        let x1 = world.get::<Position>(body).expect("a listed body's pose").0;
        let q1 = world.get::<Rotation>(body).expect("a listed body's pose").0;
        x1 + q1 * (q0.inverse() * (p - x0))
    };
    let height = |body: Entity| {
        let (p, q, c) = (
            world.get::<Position>(body).expect("a body's pose").0,
            world.get::<Rotation>(body).expect("a body's pose").0,
            world
                .get::<ComputedCenterOfMass>(body)
                .map_or(Vec3::ZERO, |c| c.0),
        );
        (p + q * c).y
    };
    let mut worst: Option<([f32; 4], Option<Entity>)> = None;
    let own = colliders_of(world, piece);
    for pair in own
        .iter()
        .flat_map(|&collider| graph.contact_pairs_with(collider))
    {
        if pair.body1 == Some(tank) || pair.body2 == Some(tank) || !pair.is_touching() {
            continue;
        }
        let other = if pair.body1 == Some(piece) {
            pair.body2
        } else {
            pair.body1
        };
        let dynamic =
            other.is_some_and(|o| world.get::<RigidBody>(o).is_some_and(|k| k.is_dynamic()));
        if dynamic && other.is_some_and(|o| height(o) >= height(piece) || !pins.is_pinned(o)) {
            continue; // Above or beside it, a load; or free, outside the chain.
        }
        // A point past the speculative margin's zero: what the piece rests on, not what nears it.
        for manifold in &pair.manifolds {
            for point in manifold.points.iter().filter(|p| p.penetration >= 0.0) {
                let past = moved(Some(piece), point.point) - moved(other, point.point);
                let along = past.dot(manifold.normal);
                let across = (past - manifold.normal * along).length();
                let travel = past.length();
                if worst.is_none_or(|(w, _)| travel > w[2]) {
                    worst = Some(([along.abs(), across, travel, point.penetration], other));
                }
            }
        }
    }
    worst
}

/// [`kl1_at`]'s reading alone.
fn kl1(world: &World, piece: Entity, tank: Entity, before: &Poses) -> Option<[f32; 4]> {
    kl1_at(world, piece, tank, before).map(|(reading, _)| reading)
}

/// KL5's channel reader: the vertical impulse (N s) each body handed the hull over the step,
/// through the sampled support's patches on its colliders and through the solver's rows with it.
fn into_hull(bed: &Bed) -> std::collections::HashMap<Entity, (f32, f32)> {
    let world = bed.app.world();
    let mut by_body: std::collections::HashMap<Entity, (f32, f32)> = Default::default();
    for contact in (world
        .get::<TrackContacts>(bed.tank)
        .expect("a driving tank")
        .0
        .iter())
    .flatten()
    {
        let Some(collider) = contact.collider else {
            continue; // Terrain: no body.
        };
        let body = world
            .get::<ColliderOf>(collider)
            .map_or(collider, |of| of.body);
        by_body.entry(body).or_default().0 +=
            crate::track::contact::rubble::source_force(contact).y * DT;
    }
    let transfers = world.resource::<crate::contact_transfer::ContactTransfers>();
    for point in transfers.solver_groups().flatten() {
        // A transfer moves `impulse` into `other` and its opposite into `reference`.
        let (body, impulse) = if point.other == bed.tank {
            (point.reference, point.impulse)
        } else if point.reference == bed.tank {
            (point.other, -point.impulse)
        } else {
            continue;
        };
        by_body.entry(body).or_default().1 += impulse.y;
    }
    by_body
}

/// Each of the tank's pairs with `piece` that touches: the tank collider's role, its deepest
/// point's overlap (m) and the normal impulse its points applied over the step (N s).
fn tank_rows(bed: &Bed, piece: Entity) -> Vec<(String, f32, f32, [f32; 3])> {
    let world = bed.app.world();
    let graph = world.resource::<ContactGraph>();
    (colliders_of(world, piece).into_iter())
        .flat_map(|own| graph.contact_pairs_with(own).map(move |pair| (own, pair)))
        .filter(|(_, pair)| {
            (pair.body1 == Some(bed.tank) || pair.body2 == Some(bed.tank)) && pair.is_touching()
        })
        .map(|(own, pair)| {
            let collider = if pair.collider1 == own {
                pair.collider2
            } else {
                pair.collider1
            };
            let points = || pair.manifolds.iter().flat_map(|m| &m.points);
            let deepest = points()
                .map(|p| p.penetration)
                .fold(f32::NEG_INFINITY, f32::max);
            let impulse = points().map(|p| p.normal_impulse).sum();
            // The deepest manifold's normal, from the tank into the piece.
            let normal = (pair.manifolds.iter())
                .max_by(|a, b| {
                    let depth = |m: &ContactManifold| {
                        m.points
                            .iter()
                            .map(|p| p.penetration)
                            .fold(f32::NEG_INFINITY, f32::max)
                    };
                    depth(a).total_cmp(&depth(b))
                })
                .map_or(Vec3::ZERO, |m| {
                    if pair.collider1 == own {
                        -m.normal
                    } else {
                        m.normal
                    }
                });
            (bed.role(collider), deepest, impulse, normal.to_array())
        })
        .collect()
}

/// What the contact reading reports through weightless rows over the step: the points whose solver
/// effective mass is zero (a pinned piece on fixed matter or on another pinned piece, every axis
/// locked), their count, summed |impulse| and largest |impulse| (N s). Nothing moves through such
/// a row, so anything reported there is what it stored.
fn weightless(world: &World) -> [f32; 3] {
    let transfers = world.resource::<crate::contact_transfer::ContactTransfers>();
    let mut reading = [0.0_f32; 3];
    for point in transfers.solver_groups().flatten() {
        if point.effective_mass == 0.0 {
            let impulse = point.impulse.length();
            reading = [
                reading[0] + 1.0,
                reading[1] + impulse,
                reading[2].max(impulse),
            ];
        }
    }
    reading
}

/// The hull's weight over the step carried through its own collision proxies, as a share: the
/// upward impulse into the hull at solver points on a tank collider that is no belt face (the
/// belly, armour and wheels' proxies), over the hull's weight × the step. Backlog row
/// `driving-22`'s question: whether the hull high-centres on loose pieces.
fn belly(bed: &Bed) -> f32 {
    use crate::track::contact::stop_contacts::BeltFace;
    let world = bed.app.world();
    let transfers = world.resource::<crate::contact_transfer::ContactTransfers>();
    let mut up = 0.0;
    for point in transfers.solver_groups().flatten() {
        // A transfer moves `impulse` into `other` and its opposite into `reference`.
        let (collider, impulse) = if point.other == bed.tank {
            (point.other_collider, point.impulse)
        } else if point.reference == bed.tank {
            (point.reference_collider, -point.impulse)
        } else {
            continue;
        };
        if world.get::<BeltFace>(collider).is_none() {
            up += impulse.y;
        }
    }
    up / (bed.mass() * world.resource::<Gravity>().0.length() * DT)
}

/// Arm A's gate print: each piece the pin judged and freed this step, by the gate that freed it
/// (`fit`, `answer`), the rests it was judged on by their support's kind (fixed, structure, body,
/// piece) and those its freed supports took.
fn gates(world: &World) -> Vec<Value> {
    (world.resource::<Pins>().judged.iter())
        .filter_map(|j| {
            Some(
                json!({"piece": j.body.to_bits(), "gate": j.gate?, "kinds": j.kinds,
                "lost": j.lost}),
            )
        })
        .collect()
}

/// A collider of the tank overlaps `piece`: a point past the speculative margin's zero.
fn overlapping(world: &World, piece: Entity, tank: Entity) -> bool {
    let graph = world.resource::<ContactGraph>();
    (colliders_of(world, piece).into_iter())
        .flat_map(|own| graph.contact_pairs_with(own))
        .filter(|pair| pair.body1 == Some(tank) || pair.body2 == Some(tank))
        .flat_map(|pair| pair.manifolds.iter().flat_map(|m| &m.points))
        .any(|point| point.penetration > 0.0)
}

fn run(case: Case, nudge_mm: f32) {
    let house = crate::construction::tests::shipped_library()
        .get("house_1")
        .expect("a shipped construction")
        .clone();
    let lightest = Laid::lightest(&house);
    let board = (lightest.iter())
        .find(|l| l.material == "Wood")
        .expect("house_1 bakes timber");
    let side = Side::Right;
    let mut bed = resting_on_flat();
    let rest = bed.hull();
    let under = middle_station(&bed, side) + Vec3::new(nudge_mm, 0.0, nudge_mm) * 1e-3;
    let outboard = side.sign() * Vec3::X;
    let share = match case {
        Case::Length(_, share) => share,
        Case::OnBricks | Case::Fixed | Case::StackFixed => 1.0,
    };
    let (long, mass) = (board.long * share, board.mass * share);
    let size = Vec3::new(long, board.height, board.short);
    let mut pieces: Vec<(&'static str, Entity)> = Vec::new();
    let mut lift = 0.0;
    let kind = match case {
        Case::Fixed | Case::StackFixed => RigidBody::Static,
        _ => RigidBody::Dynamic,
    };
    if let Case::OnBricks | Case::StackFixed = case {
        let masonry = (lightest.iter())
            .find(|l| l.material == "Brick")
            .expect("house_1 bakes brick");
        let block = Vec3::new(masonry.short, masonry.height, masonry.long);
        for (name, k) in [("brick 1", 0.5), ("brick 2", 1.5)] {
            let at = under + outboard * masonry.short * k + Vec3::Y * masonry.height / 2.0;
            let brick = spawn(&mut bed, at, block, (masonry.mass, masonry.friction), kind);
            pieces.push((name, brick));
        }
        lift = masonry.height + 0.001;
    }
    let centre = under + outboard * long / 2.0 + Vec3::Y * (lift + board.height / 2.0);
    let piece = spawn(&mut bed, centre, size, (mass, board.friction), kind);
    pieces.insert(0, ("board", piece));
    let top = lift + board.height;
    // Raised clear, its pose otherwise kept, held by the crane until it lets go.
    let ground = rest.position - rest.rotation * Vec3::Y * bed.rest_y;
    bed.place(ground + Vec3::Y * (top + CLEAR_M), rest.rotation);
    let tank = bed.tank;
    (bed.app.world_mut().entity_mut(tank)).insert((SleepingDisabled, ConstantForce::default()));
    let gravity = bed.app.world().resource::<Gravity>().0.y;
    let droop = {
        let geom = bed.geom();
        let params = shipped_spec().track.suspension.params();
        geom.side_droop_travel(side, &params).effective
    };
    let mass_hull = bed.mass();
    let weight = -gravity * mass_hull;
    let omega = std::f32::consts::TAU * CRANE_HZ;
    let raised = bed.hull().position.y;
    let label = format!("{} {:+.1}", case.name(), nudge_mm);
    println!(
        "PARK-SETUP {}",
        json!({
            "case": label, "board": [long, board.height, board.short], "mass": mass,
            "top": top, "clear": CLEAR_M, "droop": droop, "rest_y": rest.position.y,
            "hull_mass": mass_hull,
        })
    );
    let mut touched: Option<usize> = None;
    let mut released: Option<usize> = None;
    let mut tick = 0;
    while released.is_none_or(|at| tick <= at + PARK_TICKS) {
        let phase = match released {
            Some(_) => "parked",
            None if tick < SETTLE_TICKS => "settle",
            None => "lower",
        };
        let (mut crane, mut slack) = (0.0, false);
        if released.is_none() {
            // The weight, plus the spring and damper toward the target, within [0, weight]: the
            // crane only ever holds back part of the weight.
            let sunk = LOWER * DT * tick.saturating_sub(SETTLE_TICKS) as f32;
            let sinking = if phase == "settle" { 0.0 } else { -LOWER };
            let hull = bed.hull();
            let spring = omega * omega * (raised - sunk - hull.position.y);
            let damper = 2.0 * omega * (sinking - hull.velocity.y);
            crane = (weight + mass_hull * (spring + damper)).clamp(0.0, weight);
            // The damper alone can zero the force for a step when a stop kicks the hull up.
            slack = weight + mass_hull * spring <= 0.0;
            let mut hull = bed.app.world_mut().entity_mut(tank);
            hull.get_mut::<ConstantForce>().expect("the crane").0 = Vec3::Y * crane;
        }
        let before = poses(bed.app.world(), pieces.iter().map(|&(_, p)| p));
        bed.tick(0.0, 0.0);
        let into = into_hull(&bed);
        let world = bed.app.world();
        let pins = world.resource::<Pins>();
        let load = |p: Entity| {
            (pins.loaded.iter())
                .find(|(body, _)| *body == p)
                .map_or(0.0, |(_, force)| *force)
        };
        let touch = (pieces.iter())
            .any(|&(_, p)| overlapping(world, p, tank) || load(p) > 0.0 || pins.is_pinned(p));
        assert!(
            !(touch && phase == "settle"),
            "the scene starts clear: nothing touches the held hull"
        );
        let readings: Vec<Value> = (pieces.iter())
            .map(|&(name, p)| {
                let v = world.get::<LinearVelocity>(p).map_or(Vec3::ZERO, |v| v.0);
                let at = world.get::<Position>(p).expect("a piece's pose").0;
                let j = into.get(&p).copied().unwrap_or_default();
                json!({
                    "n": name, "pin": pins.is_pinned(p), "freed": pins.freed.contains(&p),
                    "load": load(p), "at": at.to_array(), "v": v.length(),
                    "kl1": kl1(world, p, tank, &before), "j": [j.0, j.1],
                    "tank": tank_rows(&bed, p), "weightless": weightless(world),
                })
            })
            .collect();
        let hull = bed.hull();
        let belt = (world
            .get::<TrackDrive>(tank)
            .expect("a driving tank")
            .sides
            .iter())
        .map(|s| s.speed.abs())
        .fold(0.0_f32, f32::max);
        println!(
            "PARK {}",
            json!({
                "case": label, "t": tick, "phase": phase, "touch": touch,
                "y": hull.position.y - rest.position.y, "hx": hull.position.x - rest.position.x, "hz": hull.position.z - rest.position.z, "w": hull.angular.to_array(), "vy": hull.velocity.y,
                "py": hull.velocity.y * mass_hull, "pitch": hull.pitch(), "roll": hull.roll(),
                "belt": belt, "crane": crane, "pieces": readings, "gates": gates(world),
            })
        );
        if touch && touched.is_none() {
            touched = Some(tick);
        }
        // The crane lets go once its spring holds nothing: the supports carry the weight.
        if phase == "lower" && slack {
            released = Some(tick);
            bed.app
                .world_mut()
                .entity_mut(tank)
                .remove::<ConstantForce>();
            println!(
                "PARK-RELEASE {}",
                json!({"case": label, "t": tick, "touch": touched})
            );
        }
        tick += 1;
        assert!(
            tick < SETTLE_TICKS + 20 * TICKS + PARK_TICKS,
            "the crane lets go within 20 s"
        );
    }
}

#[test]
#[ignore = "fixture 1 of pinning slice 1, run once on demand"]
fn park_probe() {
    let cases = [
        Case::Length("board", 1.0),
        Case::Length("half", 0.5),
        Case::Length("quarter", 0.25),
        Case::Length("eighth", 0.125),
        Case::OnBricks,
        Case::Fixed,
        Case::StackFixed,
    ];
    let jobs: Vec<(Case, f32)> = (cases.iter())
        .flat_map(|&case| NUDGES_MM.map(|nudge| (case, nudge)))
        .collect();
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                while let Some(&(case, nudge)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if std::panic::catch_unwind(|| run(case, nudge)).is_err() {
                        failed.fetch_add(1, Ordering::Relaxed);
                        println!("PARK-FAILED {} {nudge}", case.name());
                    }
                }
            });
        }
    });
    assert_eq!(failed.into_inner(), 0, "a run panicked: see PARK-FAILED");
}

/// FIXTURE: where the +0.0 run's chunk came to rest, lying (MEASURED, its step 133), for the
/// control that lays it there static.
const LANDED: Vec3 = Vec3::new(1.547, 0.1295, -3.964);
/// FIXTURE: BUILD-B's creep (READ `soft_run_probe.rs` at `1a072368d`, `CREEP_THROTTLE`).
const CREEP_THROTTLE: f32 = 0.3;
/// FIXTURE: the gap between the belt loop's front-most face and the standing chunk (m).
const AHEAD_M: f32 = 0.3;
/// FIXTURE: ticks driven at the creep, 12 s, then parked for `PARK_TICKS`.
const DRIVE_TICKS: usize = 12 * TICKS;

/// Fixture 2, the chunk on end: house_1's lightest masonry chunk stood on its smallest face ahead
/// of the right run, the tank driven onto it at the creep from rest on flat ground, then parked.
/// One `CHUNK {json}` line per tick.
fn chunk_run(nudge_mm: f32, fixed: bool) {
    use crate::track::sim::TrackRise;
    let house = crate::construction::tests::shipped_library()
        .get("house_1")
        .expect("a shipped construction")
        .clone();
    let lightest = Laid::lightest(&house);
    let masonry = (lightest.iter())
        .find(|l| l.material == "Brick")
        .expect("house_1 bakes brick");
    let side = Side::Right;
    let mut bed = resting_on_flat();
    let hull = bed.hull();
    let links = &(bed.app.world().get::<TrackRise>(bed.tank))
        .expect("a driving tank")
        .0[side.index()];
    // The loop's front-most face, body-local z (forward is body -z): the chunk stands clear of
    // every station round the belt.
    let front = (links.iter().flat_map(|link| link.face))
        .map(|p| p.x)
        .fold(f32::INFINITY, f32::min);
    let mut spans = [masonry.height, masonry.short, masonry.long];
    spans.sort_by(f32::total_cmp);
    let [across, along, up] = spans;
    let columns = bed.geom().grip_columns(side);
    let x = (columns[0].0 + columns[2].0) / 2.0;
    let at = hull.position + hull.rotation * Vec3::new(x, 0.0, front - AHEAD_M - along / 2.0);
    let nudge = Vec3::new(nudge_mm, 0.0, nudge_mm) * 1e-3;
    let chunk = if fixed {
        // Lying as the loose chunk landed: its long side along the travel.
        let size = Vec3::new(across, along, up);
        let landed = LANDED + nudge;
        spawn(
            &mut bed,
            landed,
            size,
            (masonry.mass, masonry.friction),
            RigidBody::Static,
        )
    } else {
        let centre = Vec3::new(at.x, up / 2.0, at.z) + nudge;
        let size = Vec3::new(across, up, along);
        spawn(
            &mut bed,
            centre,
            size,
            (masonry.mass, masonry.friction),
            RigidBody::Dynamic,
        )
    };
    let tank = bed.tank;
    let label = format!("chunk{} {nudge_mm:+.1}", if fixed { " fixed" } else { "" });
    println!(
        "CHUNK-SETUP {}",
        json!({"case": label, "size": [across, up, along], "mass": masonry.mass, "hull_mass": bed.mass()})
    );
    for tick in 0..SETTLE_TICKS + DRIVE_TICKS + PARK_TICKS {
        let (phase, throttle) = match tick {
            t if t < SETTLE_TICKS => ("settle", 0.0),
            t if t < SETTLE_TICKS + DRIVE_TICKS => ("drive", CREEP_THROTTLE),
            _ => ("parked", 0.0),
        };
        let before = poses(bed.app.world(), [chunk]);
        bed.tick(throttle, 0.0);
        let j = into_hull(&bed).get(&chunk).copied().unwrap_or_default();
        let world = bed.app.world();
        let pins = world.resource::<Pins>();
        let load = (pins.loaded.iter())
            .find(|(body, _)| *body == chunk)
            .map_or(0.0, |(_, force)| *force);
        let v = world
            .get::<LinearVelocity>(chunk)
            .map_or(Vec3::ZERO, |v| v.0);
        let pose = world.get::<Rotation>(chunk).expect("a piece's pose").0;
        let centre = world.get::<Position>(chunk).expect("a piece's pose").0;
        let belt = (world
            .get::<TrackDrive>(tank)
            .expect("a driving tank")
            .sides
            .iter())
        .map(|s| s.speed.abs())
        .fold(0.0_f32, f32::max);
        let hull = bed.hull();
        println!(
            "CHUNK {}",
            json!({
                "case": label, "t": tick, "phase": phase, "belt": belt, "hull_v": hull.speed(),
                "hv": hull.velocity.to_array(), "py": hull.velocity.y * bed.mass(),
                "y": hull.position.y, "pitch": hull.pitch(), "roll": hull.roll(),
                "pin": pins.is_pinned(chunk), "freed": pins.freed.contains(&chunk), "load": load,
                "v": v.length(), "at": centre.to_array(),
                "tilt": (pose * Vec3::Y).dot(Vec3::Y).clamp(-1.0, 1.0).acos().to_degrees(),
                "kl1": kl1(world, chunk, tank, &before), "j": [j.0, j.1],
                "tank": tank_rows(&bed, chunk), "gates": gates(world), "weightless": weightless(world),
            })
        );
    }
}

#[test]
#[ignore = "fixture 2 of pinning slice 1, run once on demand"]
fn chunk_probe() {
    std::thread::scope(|scope| {
        for nudge in NUDGES_MM {
            for fixed in [false, true] {
                scope.spawn(move || chunk_run(nudge, fixed));
            }
        }
    });
}

/// FIXTURE: BUILD-B's heap probe's bounds (READ `soft_run_probe.rs` at `1a072368d`): the straight
/// drive's and the pivot's (s), the approach's and the rest's (s), the rest speed (m/s), and how long
/// a stopped tank may take to sleep (s).
const STRAIGHT_S: usize = 25;
const PIVOT_S: usize = 8;
const APPROACH_S: usize = 10;
const REST_S: usize = 15;
const REST_M_S: f32 = 0.05;
const SLEEP_BOUND_S: usize = 15;

/// BUILD-B's nudge of seed `seed`: none for seed 0, else sideways and along each within half a
/// millimetre, spread by the golden-ratio sequences (READ `soft_run_probe.rs`, `nudge`).
fn heap_nudge(seed: u32) -> Vec3 {
    let spread = |step: f64| ((f64::from(seed) * step).fract() - 0.5) as f32 * 1e-3;
    match seed {
        0 => Vec3::ZERO,
        _ => Vec3::new(spread(0.618_034), 0.0, spread(0.754_878)),
    }
}

fn parked(bed: &Bed) -> bool {
    (bed.app
        .world()
        .get::<crate::track::sim::TankTransmission>(bed.tank))
    .expect("a tank carries its transmission")
    .0
    .park
}

/// Fixture 3, BUILD-B's heap probe on the pinning tree: house_1 felled to its heap, the tank
/// driven through it (`straight`) or onto its middle, parked, rested and pivoted (`pivot`), then
/// braked to park and left until it sleeps. One `HEAP {json}` line per tick: the hull's speed and
/// rise over its start, the fastest piece (speed, verdict, the tank colliders it touches), the
/// verdict census, awake pieces, and the pin's stage time, wall and CPU (µs). A step whose hull
/// speed changes by more than 3 m/s adds a `HEAP-KICK` line: the tank's piece rows, the sampled
/// support's force by what it reads, and the solver's eight largest points on the hull. A step
/// where a piece's verdict flips and its own vertical impulse into the hull changes by more than
/// KL5's 388 N s adds a `HEAP-FLIP` line: the piece, its verdicts, that impulse before and after
/// (support, solver) and the tank's rows on it. A step where the pin frees a piece adds a
/// `HEAP-GATE` line: each freed piece's gate, rests and presses, beside its record at the step
/// before. A step where a piece held at the step before is judged no more adds a `HEAP-LEFT` line
/// with that record.
///
/// `wake` (fixture 4, the wake): once the tank sleeps, a second asleep, then a 20 kg box let go
/// 2 cm over the tank's top wakes it by contact. One `WAKE {json}` line per tick from the box's
/// release: whether the tank sleeps and whether Read read it, its vertical speed and height over
/// the release, the box's height, and the upward force on the hull by channel (the sampled
/// support; the solver, by the tank collider's role; N).
fn heap_run(pivot: bool, seed: u32, wake: bool) {
    use super::rubble_climb::{APPROACH_M, Case as Climb, Heap, Mode, live_pieces, settle};
    use crate::cost::stages::{Stage, Stages};
    let shift = heap_nudge(seed);
    let label = format!(
        "{}{}-{seed}",
        if wake { "wake-" } else { "" },
        if pivot { "pivot" } else { "straight" }
    );
    let (mut bed, site) = settle(&Climb {
        label: label.clone(),
        heap: Heap::House,
        throttle: 1.0,
        offset: shift.x,
        approach_m: APPROACH_M + shift.z,
        mode: Mode::Through,
    });
    let stages = Stages::default();
    bed.app.insert_resource(stages.clone());
    let pieces = live_pieces(&mut bed);
    let start_y = bed.hull().position.y;
    let mut tick = 0;
    let mut before = bed.hull().velocity;
    // Each piece's verdict and vertical impulse into the hull at the last step (support, solver),
    // for KL5.
    let mut last: std::collections::HashMap<Entity, (char, (f32, f32))> = Default::default();
    // Arm A's gate print: each piece judged at the last step, its gate (`held` where it held) and
    // rests.
    let mut was: std::collections::HashMap<Entity, Value> = Default::default();
    // The last tick each piece was pinned.
    let mut last_pinned: std::collections::HashMap<Entity, _> = Default::default();
    let mass = bed.mass();
    let mut step = |bed: &mut Bed, throttle: f32, steer: f32, phase: &str| {
        let posed = poses(bed.app.world(), pieces.iter().copied());
        bed.tick(throttle, steer);
        let into = into_hull(bed);
        // KL1 over the pinned pieces; KL5 at each piece whose verdict changed: pinned (P), freed
        // under a station (F), or neither (-).
        let (mut kl1_worst, mut kl1_over, mut flips, mut flip_dj) =
            (None::<[f32; 4]>, 0, 0, 0.0_f32);
        // The worst KL1 reading's piece: its support (`"fixed"` or that body's verdict), whether
        // it was pinned the step before, and its speed and the tank's rows on it.
        let mut kl1_who = Value::Null;
        let mut kicks: Vec<Value> = Vec::new();
        {
            let world = bed.app.world();
            let pins = world.resource::<Pins>();
            for &p in pieces
                .iter()
                .filter(|&&p| world.get::<Position>(p).is_some())
            {
                let pinned = pins.is_pinned(p);
                if pinned && let Some((reading, support)) = kl1_at(world, p, bed.tank, &posed) {
                    kl1_over += usize::from(reading[2] > 0.0);
                    if kl1_worst.is_none_or(|w| reading[2] > w[2]) {
                        kl1_worst = Some(reading);
                        let moving = support.is_some_and(|s| {
                            world.get::<RigidBody>(s).is_some_and(|k| k.is_dynamic())
                        });
                        kl1_who = json!({"piece": p.to_bits(),
                            "support": if moving { "pinned" } else { "fixed" },
                            "was": last.get(&p).map(|&(was, _)| was.to_string()),
                            "v": world.get::<LinearVelocity>(p).map_or(0.0, |v| v.0.length()),
                            "kinds": pins.judged.iter().find(|j| j.body == p).map(|j| j.kinds),
                            "rows": tank_rows(bed, p)});
                    }
                }
                let verdict = if pinned {
                    'P'
                } else if pins.freed.contains(&p) {
                    'F'
                } else {
                    '-'
                };
                let j = into.get(&p).copied().unwrap_or_default();
                if let Some(&(was, j_was)) = last.get(&p)
                    && (was == 'P') != pinned
                {
                    flips += 1;
                    let dj = (j.0 + j.1) - (j_was.0 + j_was.1);
                    flip_dj = flip_dj.max(dj.abs());
                    // A flip whose own step passes the line: its channels and the tank's rows.
                    if dj.abs() > 388.0 {
                        kicks.push(json!({"piece": p.to_bits(), "from": was.to_string(),
                            "to": verdict.to_string(), "was": [j_was.0, j_was.1], "now": [j.0, j.1],
                            "rows": tank_rows(bed, p)}));
                    }
                }
                last.insert(p, (verdict, j));
            }
        }
        if !kicks.is_empty() {
            println!(
                "HEAP-FLIP {}",
                json!({"case": label, "t": tick, "flips": kicks})
            );
        }
        // A step whose hull speed changes by more than 3 m/s lists every piece row of the tank.
        let now = bed.hull().velocity;
        if (now - before).length() > 3.0 {
            let world = bed.app.world();
            let pins = world.resource::<Pins>();
            let rows: Vec<Value> = (pieces.iter())
                .filter(|&&p| world.get::<Position>(p).is_some())
                .filter_map(|&p| {
                    let rows = tank_rows(bed, p);
                    (!rows.is_empty()).then(|| {
                        json!({"piece": p.to_bits(), "pin": pins.is_pinned(p),
                            "freed": pins.freed.contains(&p), "rows": rows})
                    })
                })
                .collect();
            // The sampled support's force on the hull (normal load plus traction), by what it
            // reads: terrain, fixed matter, a pinned piece, anything else; and its largest load.
            let mut support = [Vec3::ZERO; 4];
            let mut largest: f32 = 0.0;
            for c in (world
                .get::<TrackContacts>(bed.tank)
                .expect("a driving tank")
                .0
                .iter())
            .flatten()
            {
                let kind = match c.collider {
                    None => 0,
                    Some(collider) => {
                        let body = world
                            .get::<ColliderOf>(collider)
                            .map_or(collider, |of| of.body);
                        if pins.is_pinned(body) {
                            2
                        } else if world.get::<RigidBody>(body).is_some_and(|b| b.is_static()) {
                            1
                        } else {
                            3
                        }
                    }
                };
                support[kind] += c.normal * c.load + c.traction;
                largest = largest.max(c.load);
            }
            // The solver's force on the hull, by the tank collider's role.
            let mut solver: std::collections::BTreeMap<String, Vec3> = Default::default();
            for (point, force) in bed.solver_points() {
                let (collider, force) = if point.other == bed.tank {
                    (point.other_collider, force)
                } else if point.reference == bed.tank {
                    (point.reference_collider, -force)
                } else {
                    continue;
                };
                *solver.entry(bed.role(collider)).or_default() += force;
            }
            let solver: std::collections::BTreeMap<String, [f32; 3]> =
                solver.into_iter().map(|(k, v)| (k, v.to_array())).collect();
            // The eight largest solver points on the hull: role, the other body (pinned or not),
            // normal into the hull, force (N).
            let mut points: Vec<(f32, Value)> = (bed.solver_points().into_iter())
                .filter_map(|(point, force)| {
                    let (collider, other, normal, force) = if point.other == bed.tank {
                        (point.other_collider, point.reference, point.normal, force)
                    } else if point.reference == bed.tank {
                        (point.reference_collider, point.other, -point.normal, -force)
                    } else {
                        return None;
                    };
                    let line = json!([
                        bed.role(collider),
                        other.to_bits(),
                        pins.is_pinned(other),
                        normal.to_array(),
                        force.to_array(),
                        point.closing_speed
                    ]);
                    Some((force.length(), line))
                })
                .collect();
            points.sort_by(|a, b| b.0.total_cmp(&a.0));
            let points: Vec<Value> = points.into_iter().take(8).map(|(_, line)| line).collect();
            println!(
                "HEAP-KICK {}",
                json!({"case": label, "t": tick, "dv": (now - before).to_array(), "rows": rows,
                    "support": support.map(|f| f.to_array()), "largest": largest, "solver": solver,
                    "points": points})
            );
        }
        before = now;
        let pin_us = stages.take_us()[Stage::Pin as usize];
        let pin_cpu_us = stages.take_cpu_us().values[Stage::Pin as usize];
        let world = bed.app.world();
        let pins = world.resource::<Pins>();
        let live = || (pieces.iter()).filter(|&&p| world.get::<Position>(p).is_some());
        let (fastest, fast) = live()
            .map(|&p| {
                (
                    p,
                    world.get::<LinearVelocity>(p).map_or(0.0, |v| v.0.length()),
                )
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .expect("the heap keeps pieces");
        let awake = live()
            .filter(|&&p| world.get::<Sleeping>(p).is_none())
            .count();
        let roles: Vec<String> = (tank_rows(bed, fastest).into_iter())
            .filter(|row| row.1 > 0.0)
            .map(|row| row.0)
            .collect();
        let hull = bed.hull();
        // The stations' normal force on a piece this step (N).
        let load = |p: Entity| {
            (pins.loaded.iter())
                .find(|&&(q, _)| q == p)
                .map_or(0.0, |&(_, force)| force)
        };
        // Each piece freed this step, beside its record at the last step.
        let freed: Vec<Value> = (pins.judged.iter())
            .filter_map(|j| {
                Some(
                    json!({"piece": j.body.to_bits(), "gate": j.gate?, "kinds": j.kinds,
                    "lost": j.lost, "passed": j.passed, "load": load(j.body),
                    "was": was.get(&j.body)}),
                )
            })
            .collect();
        if !freed.is_empty() {
            println!(
                "HEAP-GATE {}",
                json!({"case": label, "t": tick, "hull_v": hull.velocity.length(), "gates": freed})
            );
        }
        // Each piece held at the last step and not judged in this one: nothing presses it now.
        let left: Vec<Value> = (was.iter())
            .filter(|(body, record)| {
                record["gate"] == "held" && !pins.judged.iter().any(|j| j.body == **body)
            })
            .map(|(body, record)| json!({"piece": body.to_bits(), "was": record}))
            .collect();
        if !left.is_empty() {
            println!(
                "HEAP-LEFT {}",
                json!({"case": label, "t": tick, "hull_v": hull.velocity.length(), "left": left})
            );
        }
        was = (pins.judged.iter())
            .map(|j| {
                (
                    j.body,
                    json!({"gate": j.gate.unwrap_or("held"), "kinds": j.kinds,
                    "lost": j.lost, "passed": j.passed, "load": load(j.body)}),
                )
            })
            .collect();
        // The fastest piece released in the last three steps: speed (m/s), steps since pinned.
        let released = live()
            .filter(|&&p| !pins.is_pinned(p))
            .filter_map(|&p| last_pinned.get(&p).map(|&at| (p, tick - at)))
            .filter(|&(_, since)| since <= 3)
            .map(|(p, since)| {
                let v = world.get::<LinearVelocity>(p).map_or(0.0, |v| v.0.length());
                (v, since)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        for &p in live().filter(|&&p| pins.is_pinned(p)) {
            last_pinned.insert(p, tick);
        }
        println!(
            "HEAP {}",
            json!({
                "case": label, "t": tick, "phase": phase, "hull_v": hull.velocity.length(),
                "rise": hull.position.y - start_y, "fast": fast, "fast_pin": pins.is_pinned(fastest),
                "fast_freed": pins.freed.contains(&fastest), "fast_tank": roles,
                "pinned": live().filter(|&&p| pins.is_pinned(p)).count(), "freed": pins.freed.len(), "awake": awake,
                "tank_asleep": world.get::<Sleeping>(bed.tank).is_some(),
                "pin_us": pin_us, "pin_cpu_us": pin_cpu_us,
                "py": hull.velocity.y * mass, "kl1": kl1_worst, "kl1_over": kl1_over, "kl1_who": kl1_who,
                "flips": flips, "flip_dj": flip_dj, "released": released,
                "weightless": weightless(world), "live": live().count(), "belly": belly(bed),
            })
        );
        tick += 1;
    };
    if pivot {
        let middle = (site.near + site.far) / 2.0;
        let mut k = 0;
        while bed.hull().position.z > middle && k < APPROACH_S * TICKS {
            step(&mut bed, 1.0, 0.0, "approach");
            k += 1;
        }
        k = 0;
        while !parked(&bed) && k < APPROACH_S * TICKS {
            step(&mut bed, -1.0, 0.0, "approach");
            k += 1;
        }
        let (mut rested, mut k) = (0, 0);
        while rested < TICKS && k < REST_S * TICKS {
            step(&mut bed, 0.0, 0.0, "rest");
            rested = if bed.hull().speed().abs() < REST_M_S {
                rested + 1
            } else {
                0
            };
            k += 1;
        }
        for _ in 0..PIVOT_S * TICKS {
            step(&mut bed, 0.0, 1.0, "drive");
        }
    } else {
        // The belts' rear point, behind the hull origin along +z.
        let rear = (Side::ALL.iter())
            .flat_map(|&side| bed.geom().rest.get(side).iter())
            .map(|&(c, r)| c.x + r)
            .fold(f32::NEG_INFINITY, f32::max);
        let mut k = 0;
        while bed.hull().position.z + rear > site.far && k < STRAIGHT_S * TICKS {
            step(&mut bed, 1.0, 0.0, "drive");
            k += 1;
        }
    }
    let mut k = 0;
    while !parked(&bed) && k < APPROACH_S * TICKS {
        step(&mut bed, -1.0, 0.0, "stop");
        k += 1;
    }
    for _ in 0..SLEEP_BOUND_S * TICKS {
        step(&mut bed, 0.0, 0.0, "stop");
        if bed.app.world().get::<Sleeping>(bed.tank).is_some() {
            break;
        }
    }
    let asleep = |bed: &Bed| bed.app.world().get::<Sleeping>(bed.tank).is_some();
    if !wake {
        return;
    }
    if !asleep(&bed) {
        println!("WAKE-SKIP {}", json!({"case": label}));
        return;
    }
    for _ in 0..TICKS {
        step(&mut bed, 0.0, 0.0, "asleep");
    }
    let top = {
        let world = bed.app.world();
        (colliders_of(world, bed.tank).into_iter())
            .filter_map(|collider| world.get::<ColliderAabb>(collider))
            .map(|aabb| aabb.max.y)
            .fold(f32::NEG_INFINITY, f32::max)
    };
    let (size, mass) = (Vec3::splat(0.3), 20.0); // FIXTURE: the box (m, kg).
    let hull = bed.hull();
    let at = Vec3::new(hull.position.x, top + 0.02 + size.y / 2.0, hull.position.z);
    let dropped = spawn(
        &mut bed,
        at,
        size,
        (mass, Friction::new(0.6)),
        RigidBody::Dynamic,
    );
    let y0 = hull.position.y;
    for k in 0..2 * TICKS {
        step(&mut bed, 0.0, 0.0, "wake");
        let world = bed.app.world();
        let hull = bed.hull();
        let mut solver: std::collections::BTreeMap<String, f32> = Default::default();
        for (point, force) in bed.solver_points() {
            let (collider, force) = if point.other == bed.tank {
                (point.other_collider, force)
            } else if point.reference == bed.tank {
                (point.reference_collider, -force)
            } else {
                continue;
            };
            let role = bed.role(collider);
            let role = if role.starts_with("hull proxy") {
                "hull proxy".to_owned()
            } else {
                role
            };
            *solver.entry(role).or_default() += force.y;
        }
        let support: f32 = (world
            .get::<TrackContacts>(bed.tank)
            .expect("a driving tank")
            .0
            .iter())
        .flatten()
        .map(|c| (c.normal * c.load).y)
        .sum();
        println!(
            "WAKE {}",
            json!({"case": label, "k": k, "asleep": asleep(&bed),
                "free_n": Side::ALL.into_iter()
                    .map(|side| world.resource::<FreeLoads>().get(bed.tank, side).map(|links| links.iter().sum::<f32>()))
                    .sum::<Option<f32>>(),
                "vy": hull.velocity.y, "dy": hull.position.y - y0,
                "box_y": world.get::<Position>(dropped).map(|p| p.0.y),
                "weight": mass * 9.81, "hull_weight": bed.mass() * 9.81,
                "support_y": support, "solver_y": solver})
        );
    }
}

/// Fixture 4: the wake on the heap (`heap_run`'s `wake`), after each pivot run of fixture 3.
#[test]
#[ignore = "fixture 4 of pinning slice 1, run once on demand"]
fn wake_probe() {
    std::thread::scope(|scope| {
        for seed in 0..3_u32 {
            scope.spawn(move || heap_run(true, seed, true));
        }
    });
}

#[test]
#[ignore = "fixture 3 of pinning slice 1, run once on demand"]
fn heap_probe() {
    let jobs: Vec<(bool, u32)> = (0..3_u32)
        .flat_map(|seed| [false, true].map(|pivot| (pivot, seed)))
        .collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                while let Some(&(pivot, seed)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    heap_run(pivot, seed, false);
                }
            });
        }
    });
}
