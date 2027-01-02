//! The pour, in the game's environment destruction (game state only). Fixture throughout: a flat
//! chunk 1 m by 2 m and 0.25 m thick on level ground, and rubble whose numbers no material states.

use super::shown::falls_s;
use super::*;

const LAID: Vec3 = Vec3::new(1.0, 0.25, 2.0);
const RUBBLE: Rubble = Rubble {
    bulking: 1.5,
    slope: 0.4,
    bears: 1.0,
};

fn level(_: Vec2) -> Option<f32> {
    Some(0.0)
}

/// The fixture chunk with its underside's middle at `at`, turned by `turn`.
fn chunk(at: Vec3, turn: Quat) -> Crush {
    let corners = [-0.5, 0.5].map(|x| [0.0, 1.0].map(|y| [-0.5, 0.5].map(|z| Vec3::new(x, y, z))));
    let corners: Vec<Vec3> = (corners.as_flattened().as_flattened().iter())
        .map(|&corner| at + turn * (corner * LAID))
        .collect();
    Crush::of(&corners, LAID.element_product(), RUBBLE)
}

impl Surface {
    /// A ridge on level ground, 16 m long along x, as a pour lays it: `top` high over `across` (z, m),
    /// its sides `slope` steep.
    pub(crate) fn ridge(across: [f32; 2], top: f32, slope: f32) -> Self {
        let corners: Vec<Vec3> = [-8.0, 8.0]
            .into_iter()
            .flat_map(|x| [0.0, top].map(|y| across.map(|z| Vec3::new(x, y, z))))
            .flatten()
            .collect();
        let crush = Crush::of(&corners, 1.0, Rubble { slope, ..RUBBLE });
        let mut surface = Self::default();
        surface.keep(&crush.poured(Level::of(top), level));
        surface
    }
}

fn bare() -> Fill {
    Fill::from_world(&mut World::new())
}

impl Fill {
    /// Pours `crush` among `solids`, as [`Pours::pour`] does.
    fn pours(&mut self, crush: &Crush, solids: &[Solid]) -> Raised {
        self.pours_over(level, crush, solids)
    }

    fn pours_over(
        &mut self,
        ground: impl Fn(Vec2) -> Option<f32>,
        crush: &Crush,
        solids: &[Solid],
    ) -> Raised {
        let mut room = Room::default();
        room.read(crush.nodes(crush.reach()), solids);
        self.pour(crush, ground, room, |_| solids.to_vec())
    }

    fn nodes(&self) -> impl Iterator<Item = (IVec2, &Stand)> {
        self.surface.nodes.0.iter().flat_map(|(tile, nodes)| {
            (0..).zip(nodes.iter()).filter_map(move |(k, node)| {
                let within = IVec2::new(k % TILE, k / TILE);
                Some((tile * TILE + within, node.as_ref()?))
            })
        })
    }
}

/// RUBBLE BEARS OVER ITS CHUNK'S OUTLINE WHEREVER THAT LIES AND HOWEVER IT IS TURNED: a cracked chunk is
/// held to it on any part of a map. Mutant: the area about the world's origin, which rounding takes far
/// out.
#[test]
fn rubble_bears_over_the_outline_wherever_it_lies() {
    for at in [Vec3::ZERO, Vec3::new(2000.0, 0.0, -2000.0)] {
        let bears = chunk(at, Quat::from_rotation_y(0.7)).bears();
        let over = RUBBLE.bears * LAID.x * LAID.z;
        assert!((bears / over - 1.0).abs() < 0.01, "{bears} N of {over}");
    }
}

/// COMING APART COSTS A PRESS THE ROOM THE RUBBLE GAINS, AND MATTER THAT PACKS AS IT BREAKS GAINS NONE: a
/// cracked chunk would else be crushed at its first touch, paid for by the press that crushes it. Mutant:
/// the gain taken with its sign.
#[test]
fn only_rubble_that_takes_more_room_costs_work() {
    let corners = [Vec3::ZERO, Vec3::X, Vec3::ONE, Vec3::Z];
    let costs = |bulking| Crush::of(&corners, 2.0, Rubble { bulking, ..RUBBLE }).loosens();
    assert!((costs(1.5) - 1.0).abs() < 1e-5, "{} J", costs(1.5));
    assert_eq!(costs(0.8), 0.0);
}

/// CRUSHING CHANGES THE FORM OF MATTER, NEVER ITS AMOUNT: a pour adds the room its rubble takes, no
/// more and no less, round a piece in it, and into the hollow that piece leaves when it goes. A heap
/// would else grow or shrink as tanks work it. Fixture: a box over whole cells of nodes, so what it
/// takes is its own height there; the level is told up to 1/4096 m low, three thousandths of what lies
/// there (DERIVED). Mutants: the solids' room left out; the hollow under the surface forgotten.
#[test]
fn a_pour_adds_exactly_the_room_its_rubble_takes() {
    let one = RUBBLE.bulking * LAID.element_product();
    let half = Vec3::new(1.5, 0.1, 2.5) * Vec3::new(NODE, 1.0, NODE);
    let boxed = |at: IVec2| at.x.abs() <= 1 && at.y.abs() <= 2;
    let shape = Collider::cuboid(2.0 * half.x, 2.0 * half.y, 2.0 * half.z);
    let piece = Solid::of(&shape, Vec3::Y * half.y, Quat::IDENTITY, true);
    let mut fill = bare();
    let room = |fill: &Fill, taken: f32| {
        let free = fill.nodes().map(|(at, node)| {
            let taken = if boxed(at) {
                taken.min(node.top())
            } else {
                0.0
            };
            node.top() - taken
        });
        free.sum::<f32>() * NODE * NODE
    };
    let crush = chunk(Vec3::Y * 2.0 * half.y, Quat::IDENTITY);
    fill.pours(&crush, &[piece]);
    let added = room(&fill, 2.0 * half.y);
    assert!((added / one - 1.0).abs() < 4e-3, "{added} m³ of {one}");
    // The piece is gone, and its hollow lies under the next one.
    fill.pours(&chunk(Vec3::Y * 1.0, Quat::IDENTITY), &[]);
    let added = room(&fill, 0.0);
    assert!(
        (added / (2.0 * one) - 1.0).abs() < 4e-3,
        "{added} m³ of twice {one}"
    );
}

/// What `fill` holds, m³, and the room under its surface, no solid in it.
fn holds(fill: &Fill) -> [f32; 2] {
    let room = |(at, node): (IVec2, &Stand)| {
        let held = fill.matter.get(at).expect("rubble stands on matter").held;
        Vec2::new(held, node.top() - node.ground)
    };
    (fill.nodes().map(room).sum::<Vec2>() * NODE * NODE).to_array()
}

/// A POUR FILLS UP TO A BRINK AND READS NO FARTHER THAN IT FILLS: rubble does not stand on a bank
/// steeper than it can, and a search for its foot would read the whole bank, and the valley, in the
/// server's tick. Fixture: a bank 10 m deep a hand from the chunk, three pours. Mutants: nodes read on
/// once the patch holds all there is; ground past the brink covered by its own height alone; what goes
/// over the brink put under the surface before it.
#[test]
fn a_pour_ends_at_a_brink() {
    const BRINK: f32 = 0.75;
    let crush = chunk(Vec3::ZERO, Quat::IDENTITY);
    let reads = std::cell::Cell::new(0);
    let over = |fall: f32| {
        let reads = &reads;
        move |at: Vec2| {
            reads.set(reads.get() + 1);
            Some(-((at.x - BRINK).max(0.0) * fall).min(10.0))
        }
    };
    bare().pours_over(over(0.0), &crush, &[]);
    let flat = reads.take();
    for fall in [1.2, 2.0, 10.0].map(|share| share * RUBBLE.slope) {
        let mut fill = bare();
        for _ in 0..3 {
            fill.pours_over(over(fall), &crush, &[]);
            let reads = reads.take();
            // Believable: what runs over is told within as many again as the heap itself takes.
            assert!(
                reads < 3 * flat,
                "{fall}: {reads} nodes, {flat} on the flat"
            );
        }
        let past = (fill.nodes()).filter(|(at, node)| node.rubble > node.ground && at.x > 3);
        assert_eq!(past.count(), 0, "{fall}: rubble past the brink");
        let highest = (fill.nodes()).fold(0.0_f32, |top, (_, node)| top.max(node.top()));
        let brim = (BRINK - LAID.x / 2.0) * RUBBLE.slope;
        assert!(
            (highest - brim).abs() < 1e-3,
            "{fall}: {highest} m of {brim}"
        );
        let [held, room] = holds(&fill);
        // The level is told up to 1/4096 m low, over rubble some 6 cm deep (DERIVED).
        assert!(
            (held / room - 1.0).abs() < 6e-3,
            "{fall}: {held} m³ in {room}"
        );
    }
}

/// THE WORST BANK FALLS JUST AS RUBBLE STANDS, and holds a strip of it all the way down: that is its
/// length to read, never its square, or one chunk crushed on a river bank stops the server. Fixture: a
/// bank 10 m deep, 25 m long, from under the chunk. Mutant: nodes read past the patch.
#[test]
fn the_longest_pour_reads_a_strip() {
    let reads = std::cell::Cell::new(0);
    let bank = |at: Vec2| {
        reads.set(reads.get() + 1);
        Some(-(at.x * RUBBLE.slope).clamp(0.0, 10.0))
    };
    let mut fill = bare();
    fill.pours_over(bank, &chunk(Vec3::ZERO, Quat::IDENTITY), &[]);
    let covers = |(_, node): &(IVec2, &Stand)| node.rubble > node.ground;
    let covered = fill.nodes().filter(covers).count();
    let farthest = (fill.nodes().filter(covers)).fold(0, |far, (at, _)| far.max(at.x));
    assert!(farthest as f32 * NODE > 20.0, "fixture: to node {farthest}");
    // Once for the level and once for the surface.
    let reads = reads.get();
    assert!(reads < 3 * covered, "{reads} nodes for {covered}");
    let [held, room] = holds(&fill);
    let one = RUBBLE.bulking * LAID.element_product();
    assert!((held / one - 1.0).abs() < 2e-3, "{held} m³ of {one}");
    // The level is told up to 1/4096 m low, over rubble some 9 mm deep (DERIVED).
    assert!((room / one - 1.0).abs() < 0.04, "{room} m³ of {one}");
}

/// A POUR THAT STOPPED AT A BRINK STOPS THERE ON EVERY MACHINE: one that fuses its multiply-adds reads the
/// ground a rounding lower, and would draw the rubble down the whole bank. Fixture: a brink a millionth
/// of a metre over a level that can be told, and ground read 1e-5 m lower, an `f32`'s rounding of a
/// world height of 100 m. Mutant: the level told as it rounds.
#[test]
fn a_level_told_at_a_brink_stays_before_it_on_every_machine() {
    // The brink lies 0.25 m out, so the rubble clears it at 0.1 m over the ground: at 0.125001 m.
    const LIFT: f32 = 0.025_001;
    let bank = |lower: f32| move |at: Vec2| Some(LIFT - lower - (at.x - 0.75).clamp(0.0, 10.0));
    let crush = chunk(Vec3::Y * LIFT, Quat::IDENTITY);
    let level = bare().pours_over(bank(0.0), &crush, &[]).level;
    let brim = LIFT + 0.25 * RUBBLE.slope;
    assert!((brim - level.height()).abs() < 1e-3, "fixture: {level:?}");
    for lower in [0.0, 1e-5] {
        let poured = crush.poured(level, bank(lower));
        let past = |(at, stand): &&(IVec2, Stand)| at.x > 3 && stand.rubble > stand.ground;
        assert_eq!(
            poured.iter().filter(past).count(),
            0,
            "read {lower} m lower"
        );
    }
}

/// RUBBLE THAT FINDS NO ROOM UNDER ITS CHUNK'S TOP IS GONE, AND THE REST FILLS IT: a pour in a pit
/// ends, though no level holds it all. Fixture: a pit a hand wider than the chunk, its rim above the
/// chunk's top. Mutant: such a pour left at the lowest level.
#[test]
fn a_pit_fills_to_the_chunks_top() {
    let pit = |at: Vec2| {
        Some(if at.abs().cmple(Vec2::new(0.6, 1.1)).all() {
            0.0
        } else {
            1.0
        })
    };
    let mut fill = bare();
    fill.pours_over(pit, &chunk(Vec3::ZERO, Quat::IDENTITY), &[]);
    let inside = || fill.nodes().filter(|(_, node)| node.ground < 1.0);
    assert!(inside().count() > 0, "fixture: nodes in the pit");
    for (at, node) in inside() {
        assert_eq!(node.top(), LAID.y, "{at}");
    }
}

/// NO RUBBLE STANDS HIGHER THAN THE CHUNK IT CAME FROM, however much is there already: a crush under
/// a track never lifts it. And no level is told that the edge which receives it refuses, or a client would
/// lose its match where heaps grow. Mutants: the cap at the chunk's top dropped; the level sought past the
/// highest the crush states.
#[test]
fn no_rubble_stands_above_the_chunk_it_came_from() {
    let mut fill = bare();
    let crush = chunk(Vec3::ZERO, Quat::IDENTITY);
    for _ in 0..12 {
        let level = fill.pours(&crush, &[]).level;
        assert!(crush.stands_to(level), "{level:?}");
    }
    let highest = (fill.nodes()).fold(0.0_f32, |top, (_, node)| top.max(node.top()));
    assert!(highest > 0.9 * LAID.y, "fixture: twelve fill it to its top");
    assert!(highest <= LAID.y, "{highest} m");
}

/// NO SIDE OF THE RUBBLE IS STEEPER THAN IT STANDS UNDER A LOAD, whatever lay how: nothing slides or
/// flows after a pour, so nothing has to move it. Fixture: chunks tilted and turned over one
/// another. Mutant: the distance taken from the chunk's bounds or middle, not its outline.
#[test]
fn no_side_is_steeper_than_the_slope() {
    let mut fill = bare();
    for k in 0..6 {
        let at = Vec3::new(0.3 * k as f32, 0.2 * k as f32, 0.17 * k as f32);
        fill.pours(
            &chunk(at, Quat::from_euler(EulerRot::YXZ, k as f32, 0.4, 0.3)),
            &[],
        );
    }
    let mut met = 0;
    for (at, node) in fill.nodes() {
        for by in [IVec2::X, IVec2::Y, IVec2::ONE, IVec2::new(1, -1)] {
            let Some(next) = fill.surface.nodes.get(at + by) else {
                continue;
            };
            let apart = by.as_vec2().length() * NODE;
            let rise = (next.top() - node.top()).abs() / apart;
            met += usize::from(rise > 0.9 * RUBBLE.slope);
            assert!(rise <= RUBBLE.slope * 1.001, "{rise} at {at}");
        }
    }
    assert!(met > 0, "fixture: some side stands at the slope");
}

/// THE ORDER OF THE POURS DOES NOT MATTER TO THE SURFACE THEY LEAVE: whoever is told each pour's one
/// level lays the same ground, in whatever order they come. Mutant: a pour that adds to the surface
/// in place of raising it.
#[test]
fn the_same_levels_in_any_order_leave_one_surface() {
    let chunks = [0.0, 0.6, 1.1].map(|x| chunk(Vec3::X * x, Quat::from_rotation_y(x)));
    let mut poured = bare();
    let levels = (chunks.each_ref()).map(|crush| poured.pours(crush, &[]).level);
    let mut told = Surface::default();
    for k in [2, 0, 1] {
        told.keep(&chunks[k].poured(levels[k], level));
    }
    let mut met = 0;
    for (at, node) in poured.nodes() {
        met += usize::from(node.top() > 0.0);
        assert_eq!(told.top(at).unwrap_or(0.0), node.top(), "{at}");
    }
    assert!(met > 0, "fixture: rubble stands");
}

/// WHAT A RAY MEETS IS THE SURFACE THE FACETS ARE: a drawn belt would else hang over the rubble or
/// lie in it, and the free camera look out from inside. Fixture: rays from over two crushed chunks to
/// points in and under them, from all round, one along an axis and one straight down among them.
/// Mutants: a cell's second facet left out; a step along the wrong axis; one that starts under the
/// rubble read as clear.
#[test]
fn a_ray_meets_the_surface_its_facets_are() {
    let mut surface = Surface::default();
    for x in [0.0, 1.3] {
        let crush = chunk(Vec3::X * x, Quat::from_rotation_y(x));
        surface.keep(&crush.poured(Level::of(0.3), level));
    }
    let gap = |at: Vec3| (surface.facet(at.xz())).map_or(f32::INFINITY, |(top, _)| at.y - top);
    let from = Vec3::new(0.1, 0.9, 0.2);
    let mut met = 0;
    for k in 0..200 {
        let turn = k as f32 * std::f32::consts::FRAC_PI_4;
        let to = Vec3::new(turn.cos(), 0.0, turn.sin()) * (k / 8) as f32 * 0.17;
        let way = (to - from.with_y(0.95)).with_y(-0.95);
        /// Fixture: how finely the facets are read along the ray.
        const PARTS: u32 = 4000;
        let share = |part: u32| part as f32 / PARTS as f32;
        let first = (0..=PARTS).find(|&part| gap(from + way * share(part)) <= 0.0);
        let hit = surface.cast(from, way, 1.0);
        match (hit, first) {
            (Some(hit), Some(first)) => {
                met += 1;
                assert!((hit - share(first)).abs() < 2.0 / PARTS as f32, "{way}");
            }
            (None, None) => {}
            // The ray leaves the raised cells between two readings.
            (hit, first) => assert!(
                hit.is_none_or(|hit| gap(from + way * hit).abs() < 1e-3),
                "{way}: {hit:?} against {first:?}"
            ),
        }
    }
    assert!(met > 50, "fixture: {met} of them end in the rubble");
    assert_eq!(surface.cast(Vec3::Y * 0.1, Vec3::Y, 1.0), Some(0.0));
}

/// THE SHOWN SURFACE ENDS AT THE AUTHORITY'S, to the last bit, and never stands over it on the way: the
/// drawn belts ride it, and the sim's ride the other. It runs: some node rises only after the crush, none
/// sinks or, beyond the chunk, stands up in a blink, and a player who joins late sees the end at once.
/// Mutants: the last node left where its own arrival had it; a node beyond the chunk that rises at once, or
/// in one step.
#[test]
fn rubble_runs_out_to_the_authoritys_surface() {
    let about = || (-20..=20).flat_map(|x| (-20..=20).map(move |y| IVec2::new(x, y)));
    let nodes =
        |surface: &Surface| -> Vec<Stand> { about().filter_map(|at| surface.node(at)).collect() };
    // Two that overlap, the second while the first still runs; ticks of 10 ms.
    let crushes = [(0, Vec3::ZERO), (10, Vec3::new(0.6, 0.1, 0.4))]
        .map(|(tick, at)| (tick, chunk(at, Quat::IDENTITY)));
    let to = Level::of(0.3);
    let shows = |ticks: &[u32]| {
        let (mut runs, mut shown) = (Runs::default(), Surface::default());
        let mut seen: Vec<Vec<Stand>> = Vec::new();
        let mut waiting = crushes.iter().peekable();
        for &now in ticks {
            while let Some((tick, crush)) = waiting.next_if(|(tick, _)| *tick <= now) {
                runs.start(&shown, crush, crush.poured(to, level), *tick);
            }
            runs.advance(&mut shown, |tick| Some((now - tick) as f32 * 0.01));
            seen.push(nodes(&shown));
        }
        seen
    };
    let mut told = Surface::default();
    for (_, crush) in &crushes {
        told.keep(&crush.poured(to, level));
    }
    let under = |at: IVec2| {
        let at = at.as_vec2() * NODE;
        crushes.iter().any(|(_, crush)| crush.away(at) <= 0.0)
    };
    let under: Vec<bool> = (about().filter(|&at| told.node(at).is_some()))
        .map(under)
        .collect();
    let told = nodes(&told);
    let seen = shows(&(0..300).collect::<Vec<_>>());
    assert!(seen[0].iter().any(|stand| stand.top() > 0.0), "under it");
    let stands = |seen: &[Stand]| seen.iter().filter(|stand| stand.top() > 0.0).count();
    assert!(stands(&seen[10]) < stands(&told), "beyond it later");
    for pair in seen[10..].windows(2) {
        for (k, (was, is)) in pair[0].iter().zip(&pair[1]).enumerate() {
            let rises = is.rubble - was.rubble;
            assert!(rises >= 0.0 && is.rubble <= told[k].rubble);
            // Believable: brick falls no faster from a man's height.
            assert!(under[k] || rises < 0.06, "{rises} m in a frame");
        }
    }
    assert!(seen.last() == Some(&told), "where it ends");
    // Believable: a wall piece's brick lies still within a second or so, of 10 ms frames.
    let ends = seen.iter().position(|stands| *stands == told);
    assert!(
        ends.is_some_and(|ends| (20..160).contains(&ends)),
        "{ends:?}"
    );
    assert!(shows(&[300])[0] == told, "read late");
}

/// RUBBLE FALLS BEFORE IT LIES: under a chunk crushed high in a wall nothing stands until it is down. A
/// mound there while its bricks are in the air comes out of nothing. Mutant: what is under a chunk
/// stands at once, whatever that hung over.
#[test]
fn rubble_of_a_chunk_that_hung_stands_once_it_is_down() {
    let crush = chunk(Vec3::Y, Quat::IDENTITY);
    let (mut runs, mut shown) = (Runs::default(), Surface::default());
    runs.start(&shown, &crush, crush.poured(Level::of(0.3), level), 0);
    let mut stands = |runs: &mut Runs, share: f32| {
        runs.advance(&mut shown, |_| Some(share * falls_s(1.0)));
        shown.top(IVec2::ZERO)
    };
    assert_eq!(stands(&mut runs, 0.9), Some(0.0), "in the air");
    let down = stands(&mut runs, 1.1);
    assert!(
        down > Some(0.1) && down == runs.told().top(IVec2::ZERO),
        "{down:?}"
    );
}
