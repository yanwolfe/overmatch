//! Pinning slice 1's fixture 1, the parked piece (the game's track physics on loose building
//! pieces, game state only), kept out of the tree. The tank rests on the flat card; its right
//! run's middle station marks where the piece goes; the hull is raised clear, the pieces are laid,
//! the scene settles with the hull held weightless, then a crane lowers its origin at a creep, its
//! turn and sway free, until its support carries its weight over a step; the crane lets go and the
//! tank parks for four seconds, kept awake throughout so loose and fixed read alike. Cases, three nudged placements each (0, +0.5 and -0.5 mm along world x and z):
//! (a) house_1's lightest timber, the board, laid across the run and held by one end, as the carry
//! probe lays it; (b) its half, quarter and eighth (same section and material, that share of its
//! length and mass); (c) the board on two of house_1's lightest brick chunks; (d) the board of (a)
//! as a static body on the same layers, for the lift.
//!
//! Wire it as the report's "How to re-run" says, then:
//!
//! `scripts/serial-cargo test --lib --features dev_ui,bitprobe park_probe -- --ignored --nocapture`
//!
//! One `PARK {json}` line per tick: the phase, the hull's height, vertical speed and momentum,
//! pitch and roll, the belts' fastest speed, first touch (a station bears on a piece or a tank
//! collider overlaps one), and per piece its verdict (pinned, or freed under a station), the
//! stations' normal force on it, its centre, its speed, its fastest point's speed past what it
//! touches but the tank, its deepest sink into that, and the push-out rate of that pair.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::track::contact::pin::Pins;
use crate::track::sim::TrackDrive;

const THREADS: usize = 4;
const NUDGES_MM: [f32; 3] = [0.0, 0.5, -0.5];
/// FIXTURE: how far the hull is raised above its rest, past the tallest piece's top (m): clear of
/// every piece by more than the run's droop travel (printed).
const CLEAR_M: f32 = 0.30;
/// FIXTURE: the lowering speed (m/s).
const LOWER: f32 = 0.1;
/// FIXTURE: ticks the held scene settles before the hull is lowered.
const SETTLE_TICKS: usize = TICKS;
/// FIXTURE: ticks parked after the crane lets go, 4 s.
const PARK_TICKS: usize = 4 * TICKS;
/// DERIVED: Avian's contact push-out rate (1/s), ω / (2ζ + hω) at ζ 10, h = 31.25 ms / 6: at its
/// 24 Hz between bodies of one rank, 48 Hz against a higher rank (READ `solver/plugin.rs:640-646`,
/// `solver/contact/mod.rs:182-186`).
const PUSH_OUT_EQUAL: f32 = 7.26;
const PUSH_OUT_RANKED: f32 = 13.98;

#[derive(Clone, Copy, Debug)]
enum Case {
    /// (a), (b): a length of the board keeping this share of its length and mass, held by one end.
    Length(&'static str, f32),
    /// (c): the board on two bricks.
    OnBricks,
    /// (d): the board of (a), static.
    Fixed,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::Length(name, _) => name,
            Self::OnBricks => "on bricks",
            Self::Fixed => "fixed",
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

/// Per piece after a step: its fastest contact point's speed past a support it touches (a body
/// whose centre lies lower, or fixed matter; the tank left out), its deepest sink into one, and the
/// push-out rate of the pair it sinks deepest into.
fn against_supports(world: &World, piece: Entity, tank: Entity) -> (f32, f32, f32) {
    let graph = world.resource::<ContactGraph>();
    let velocity = |body: Option<Entity>, at: Vec3| {
        let Some(body) = body else {
            return Vec3::ZERO;
        };
        let (Some(v), Some(w), Some(p), Some(q), Some(c)) = (
            world.get::<LinearVelocity>(body),
            world.get::<AngularVelocity>(body),
            world.get::<Position>(body),
            world.get::<Rotation>(body),
            world.get::<ComputedCenterOfMass>(body),
        ) else {
            return Vec3::ZERO; // A body with no motion state: fixed.
        };
        v.0 + w.0.cross(at - (p.0 + q.0 * c.0))
    };
    let rank = |body: Option<Entity>| {
        body.map_or(i16::from(i8::MAX) + 1, |body| {
            match world.get::<RigidBody>(body) {
                Some(kind) if kind.is_dynamic() => {
                    i16::from(world.get::<Dominance>(body).map_or(0, |d| d.0))
                }
                _ => i16::from(i8::MAX) + 1,
            }
        })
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
    let (mut fastest, mut sink, mut rate) = (0.0_f32, 0.0_f32, 0.0_f32);
    for pair in graph.contact_pairs_with(piece) {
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
        if dynamic && other.is_some_and(|o| height(o) >= height(piece)) {
            continue; // Above or beside it: a load, not a support.
        }
        let ranked = rank(other) != rank(Some(piece));
        // A point past the speculative margin's zero: what the piece rests on, not what nears it.
        for point in
            (pair.manifolds.iter().flat_map(|m| &m.points)).filter(|p| p.penetration >= 0.0)
        {
            let past = velocity(Some(piece), point.point) - velocity(other, point.point);
            fastest = fastest.max(past.length());
            if point.penetration > sink {
                sink = point.penetration;
                rate = if ranked {
                    PUSH_OUT_RANKED
                } else {
                    PUSH_OUT_EQUAL
                };
            }
        }
    }
    (fastest, sink, rate)
}

/// Each of the tank's pairs with `piece` that touches: the tank collider's role, its deepest
/// point's overlap (m) and the normal impulse its points applied over the step (N s).
fn tank_rows(bed: &Bed, piece: Entity) -> Vec<(String, f32, f32)> {
    let world = bed.app.world();
    (world.resource::<ContactGraph>().contact_pairs_with(piece))
        .filter(|pair| {
            (pair.body1 == Some(bed.tank) || pair.body2 == Some(bed.tank)) && pair.is_touching()
        })
        .map(|pair| {
            let collider = if pair.collider1 == piece {
                pair.collider2
            } else {
                pair.collider1
            };
            let points = || pair.manifolds.iter().flat_map(|m| &m.points);
            let deepest = points()
                .map(|p| p.penetration)
                .fold(f32::NEG_INFINITY, f32::max);
            let impulse = points().map(|p| p.normal_impulse).sum();
            (bed.role(collider), deepest, impulse)
        })
        .collect()
}

/// A collider of the tank overlaps `piece`: a point past the speculative margin's zero.
fn overlapping(world: &World, piece: Entity, tank: Entity) -> bool {
    (world.resource::<ContactGraph>().contact_pairs_with(piece))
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
        Case::OnBricks | Case::Fixed => 1.0,
    };
    let (long, mass) = (board.long * share, board.mass * share);
    let size = Vec3::new(long, board.height, board.short);
    let mut pieces: Vec<(&'static str, Entity)> = Vec::new();
    let mut lift = 0.0;
    if let Case::OnBricks = case {
        let masonry = (lightest.iter())
            .find(|l| l.material == "Brick")
            .expect("house_1 bakes brick");
        let block = Vec3::new(masonry.short, masonry.height, masonry.long);
        for (name, k) in [("brick 1", 0.5), ("brick 2", 1.5)] {
            let at = under + outboard * masonry.short * k + Vec3::Y * masonry.height / 2.0;
            let brick = spawn(
                &mut bed,
                at,
                block,
                (masonry.mass, masonry.friction),
                RigidBody::Dynamic,
            );
            pieces.push((name, brick));
        }
        lift = masonry.height + 0.001;
    }
    let kind = match case {
        Case::Fixed => RigidBody::Static,
        _ => RigidBody::Dynamic,
    };
    let centre = under + outboard * long / 2.0 + Vec3::Y * (lift + board.height / 2.0);
    let piece = spawn(&mut bed, centre, size, (mass, board.friction), kind);
    pieces.insert(0, ("board", piece));
    let top = lift + board.height;
    // Raised clear, its pose otherwise kept, held weightless until the crane lets go.
    let ground = rest.position - rest.rotation * Vec3::Y * bed.rest_y;
    bed.place(ground + Vec3::Y * (top + CLEAR_M), rest.rotation);
    let tank = bed.tank;
    (bed.app.world_mut().entity_mut(tank)).insert((SleepingDisabled, GravityScale(0.0)));
    let gravity = bed.app.world().resource::<Gravity>().0.y;
    let raised = bed.hull().position.y;
    let droop = {
        let geom = bed.geom();
        let params = shipped_spec().track.suspension.params();
        geom.side_droop_travel(side, &params).effective
    };
    let mass_hull = bed.mass();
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
        if released.is_none() {
            let lowered = LOWER * DT * tick.saturating_sub(SETTLE_TICKS) as f32;
            let mut hull = bed.app.world_mut().entity_mut(tank);
            hull.get_mut::<Position>().expect("tank position").0.y = raised - lowered;
            if phase == "settle" {
                hull.get_mut::<LinearVelocity>().expect("tank velocity").0 = Vec3::ZERO;
                hull.get_mut::<AngularVelocity>().expect("tank spin").0 = Vec3::ZERO;
            } else {
                hull.get_mut::<LinearVelocity>().expect("tank velocity").0.y = -LOWER;
            }
        }
        bed.tick(0.0, 0.0);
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
                let (past, sink, rate) = against_supports(world, p, tank);
                json!({
                    "n": name, "pin": pins.is_pinned(p), "freed": pins.freed.contains(&p),
                    "load": load(p), "at": at.to_array(), "v": v.length(), "past": past,
                    "sink": sink, "rate": rate, "tank": tank_rows(&bed, p),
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
                "y": hull.position.y - rest.position.y, "vy": hull.velocity.y,
                "py": hull.velocity.y * mass_hull, "pitch": hull.pitch(), "roll": hull.roll(),
                "belt": belt, "pieces": readings,
            })
        );
        if touch && touched.is_none() {
            touched = Some(tick);
        }
        // The crane lets go once the support's vertical impulse over a step carries the hull's
        // weight, and gives the hull that step's gravity, which it held off.
        if phase == "lower" && hull.velocity.y + LOWER >= -gravity * DT {
            released = Some(tick);
            let mut hull = bed.app.world_mut().entity_mut(tank);
            hull.remove::<GravityScale>();
            hull.get_mut::<LinearVelocity>().expect("tank velocity").0.y += gravity * DT;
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
