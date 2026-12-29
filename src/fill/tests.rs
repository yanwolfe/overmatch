//! The pour, in the game's environment destruction (game state only). Fixture throughout: a flat
//! chunk 1 m by 2 m and 0.25 m thick on level ground, and rubble whose numbers no material states.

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

fn bare() -> Fill {
    Fill::from_world(&mut World::new())
}

impl Fill {
    /// Pours `crush` among `solids`, as [`Pours::pour`] does.
    fn pours(&mut self, crush: &Crush, solids: &[Solid]) {
        let read = |reach| Room::read(crush, reach, level, solids);
        self.pour(crush, level, read(crush.reach()), read);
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

/// CRUSHING CHANGES THE FORM OF MATTER, NEVER ITS AMOUNT: a pour adds the room its rubble takes, no
/// more and no less, round a piece in it, and into the hollow that piece leaves when it goes. A heap
/// would else grow or shrink as tanks work it. Fixture: a box over whole cells of nodes, so what it
/// takes is its own height there; the level is told to 1/8192 m, a thousandth of what lies there
/// (DERIVED). Mutants: the solids' room left out; the hollow under the surface forgotten.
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
    assert!((added / one - 1.0).abs() < 2e-3, "{added} m³ of {one}");
    // The piece is gone, and its hollow lies under the next one.
    fill.pours(&chunk(Vec3::Y * 1.0, Quat::IDENTITY), &[]);
    let added = room(&fill, 0.0);
    assert!(
        (added / (2.0 * one) - 1.0).abs() < 2e-3,
        "{added} m³ of twice {one}"
    );
}

/// NO RUBBLE STANDS HIGHER THAN THE CHUNK IT CAME FROM, however much is there already: a crush under
/// a track never lifts it. Mutant: the cap at the chunk's top dropped.
#[test]
fn no_rubble_stands_above_the_chunk_it_came_from() {
    let mut fill = bare();
    for _ in 0..12 {
        fill.pours(&chunk(Vec3::ZERO, Quat::IDENTITY), &[]);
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
    let levels = chunks.each_ref().map(|crush| {
        let wide = Room::read(crush, 3.0, level, &[]);
        let raised = poured.pour(crush, level, wide, |_| unreachable!("3 m holds it"));
        raised.level
    });
    let mut told = Surface::default();
    for k in [2, 0, 1] {
        told.keep(&chunks[k], levels[k], level);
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
        surface.keep(&crush, Level::of(0.3), level);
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
