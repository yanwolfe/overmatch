//! The map's ponds: standing water that is looked at, and kept clear of new tanks ([`footprints`]). Tracks,
//! rounds and the aim meet the bed under it, whose floor is slow because the map paints it with its slowest
//! ground (`ponds::tests::the_shipped_ponds_stand_over_the_slowest_ground`).
//!
//! The water itself is view only (ADR-0014): the client's roots mount [`plugin`]. Where it stands is the map's
//! `ponds.ron`, which `scripts/map/build_map.py` writes from the drawing the land was made from.
//! How it looks and how deep it may be is one for every map (`assets/terrain/ponds.ron`), and it mirrors as
//! the ground's pools do ([`crate::terrain_blend::water_reflectance`]): the sky, and before it the land
//! round the pond ([`bank`]), under a ripple ([`water`]).
//!
//! A pond is one flat, opaque mesh: every cell of the height grid it wets ([`fill`]), whole, at its level.
//! So its shore is where the ground cuts the plane, and no outline can disagree with the land.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, TaskPool};
use serde::Deserialize;

use crate::assets::require_text;
use crate::checked::{Positive, Share};
use crate::ground_field::GroundField;
use crate::ground_types::GroundTypes;
use crate::map::{DRAW_AGAIN, MapManifest};
use crate::provenance::{Sourced, from_shipped_str};
use crate::render_policy::VisualScope;
use crate::sky::Sky;
use crate::terrain_blend::GroundFromAfar;
use crate::terrain_grid::{HeightGrid, TERRAIN_MESH_USAGE, node_world_coord};
use crate::terrain_shadow::TerrainShadow;
use crate::warm_up;

mod bank;
mod water;
use bank::Bank;
pub(crate) use water::PondMaterial;
use water::Water;

pub(crate) fn plugin(app: &mut App) {
    // The water binds the terrain shadow, so it is made after the world's.
    app.add_plugins(MaterialPlugin::<PondMaterial>::default())
        .add_systems(
            Startup,
            read.pipe(stand).after(crate::world::spawn_environment),
        )
        .add_observer(show_specimen);
}

/// What every pond of every map shares.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Look {
    /// The mud in it, sRGB, as it would look with no mirror over it.
    srgb: Sourced<[Share; 3]>,
    ripple: water::Ripple,
    /// The deepest a pond may be, m.
    wade_m: Sourced<Positive>,
}

impl Look {
    fn shipped() -> Self {
        let text = include_str!("../assets/terrain/ponds.ron");
        from_shipped_str("assets/terrain/ponds.ron", text).unwrap_or_else(|error| panic!("{error}"))
    }
}

/// The map's file as written. Its names are for a refusal alone: they lead to what has to be mended.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Written {
    /// The drawing the land was made from, a file beside `scripts/map/build_map.py`.
    drawing: String,
    ponds: Vec<WrittenPond>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WrittenPond {
    name: String,
    /// World XZ of a point in it, m.
    inside: [f32; 2],
    level_m: Sourced<f32>,
}

/// A pond's water.
#[derive(Component)]
struct Pond;

/// Where a pond stands: the cells of the height grid it wets, each by its lowest node, and its level.
#[derive(Debug)]
struct Filled {
    cells: Vec<[usize; 2]>,
    level_m: f32,
}

/// A pond as it is drawn, before it stands.
struct Drawn {
    surface: Mesh,
    water: Water,
}

/// The ponds of a map under one sky, before they stand.
pub(crate) struct Ponds(Vec<Drawn>);

/// The played map's ponds, where the world stands on that map's own land; no other land has any.
fn read(
    sky: Res<Sky>,
    ground: Res<GroundField>,
    grid: Option<Res<HeightGrid>>,
    manifest: Option<Res<MapManifest>>,
) -> Option<Ponds> {
    if !ground.is_the_maps() {
        return None;
    }
    let (grid, manifest) = grid
        .zip(manifest)
        .expect("the map's ground is read beside its heights and its manifest");
    let pool = ComputeTaskPool::get_or_init(TaskPool::default);
    Some(under(*sky, &ground, &grid, &manifest, pool))
}

/// The ponds of the map `manifest` tells of under `sky`, on its own `ground` and heights, worked out on
/// `pool`'s threads.
pub(crate) fn under(
    sky: Sky,
    ground: &GroundField,
    grid: &HeightGrid,
    manifest: &MapManifest,
    pool: &TaskPool,
) -> Ponds {
    let look = Look::shipped();
    let started = Instant::now();
    let ponds = load(&crate::assets::asset_root(), grid, look.wade_m.0.0);
    let filled = started.elapsed();
    let light = sky.land_light();
    let afar = GroundFromAfar::new(manifest, &GroundTypes::load_shipped(), sky.ground_weather());
    // In the open sun: the shade one hill throws on another is not in it.
    let seen = |at: Vec2, off_m: f32| {
        light.seen(afar.albedo(ground.weights_at(at)), facing(grid, at), off_m)
    };
    let mut places = 0;
    let drawn: Vec<Drawn> = (ponds.iter())
        .map(|pond| {
            let bank = Bank::round(grid, &pond.cells, pond.level_m, seen, pool);
            places += bank.places.element_product();
            Drawn {
                surface: surface(grid, pond),
                water: Water::new(&look, &bank, sky.toward_sun()),
            }
        })
        .collect();
    info!(
        "ponds: {} filled in {:.1} ms, the land round them seen from {places} places in {:.1} ms",
        drawn.len(),
        filled.as_secs_f64() * 1000.0,
        (started.elapsed() - filled).as_secs_f64() * 1000.0,
    );
    Ponds(drawn)
}

/// Put `ponds` in the place of those that stand.
pub(crate) fn stand_anew(world: &mut World, ponds: Option<Ponds>) {
    let old: Vec<Entity> = world
        .query_filtered::<Entity, With<Pond>>()
        .iter(world)
        .collect();
    for pond in old {
        world.despawn(pond);
    }
    world
        .run_system_cached_with(stand, ponds)
        .expect("a world that is drawn has what a pond is made with");
}

/// The way the ground of `grid` faces at world XZ `at`, over a cell to each side.
fn facing(grid: &HeightGrid, at: Vec2) -> Vec3 {
    let step = grid.cell_m();
    let falls = |by: Vec2| {
        let [before, after] = [at - by, at + by].map(|at| grid.height_at(at.x, at.y));
        before - after
    };
    Vec3::new(falls(Vec2::X * step), 2.0 * step, falls(Vec2::Y * step)).normalize()
}

/// The ground in world XZ that the played map's ponds cover, on its own heights: where no new tank stands
/// ([`crate::world::SpawnObstacles`]).
pub(crate) fn footprints(grid: &HeightGrid) -> Vec<Rect> {
    let wade_m = Look::shipped().wade_m.0.0;
    (load(&crate::assets::asset_root(), grid, wade_m).into_iter())
        .flat_map(|pond| strips(grid, pond.cells))
        .collect()
}

/// `cells` of `grid` in world XZ, each run of them along a row as one rectangle.
fn strips(grid: &HeightGrid, mut cells: Vec<[usize; 2]>) -> Vec<Rect> {
    cells.sort_unstable_by_key(|&[i, j]| [j, i]);
    let node = |i, j| Vec2::new(node_world_coord(grid, i), node_world_coord(grid, j));
    (cells.chunk_by(|west, east| west[1] == east[1] && west[0] + 1 == east[0]))
        .map(|run| {
            let ([west, row], [east, _]) = (run[0], run[run.len() - 1]);
            Rect::from_corners(node(west, row), node(east + 1, row + 1))
        })
        .collect()
}

/// Where the selected map says its ponds are.
pub(crate) fn path(root: &Path) -> PathBuf {
    crate::map::map_dir(root).join("ponds.ron")
}

/// The selected map's ponds under `root`, the file's text and what it says; a file that is missing or
/// refused panics naming itself. The map's digest folds the text this returns.
pub(crate) fn written(root: &Path) -> (String, Written) {
    let path = path(root);
    let text = require_text(&path, DRAW_AGAIN);
    let written = from_shipped_str(&path.display().to_string(), &text)
        .unwrap_or_else(|error| panic!("map: {error}"));
    (text, written)
}

fn load(root: &Path, grid: &HeightGrid, wade_m: f32) -> Vec<Filled> {
    filled(&written(root).1, grid, wade_m).unwrap_or_else(|error| panic!("{error}"))
}

/// The ponds `written`, filled on `grid`, or what is wrong with the drawing they were made from.
fn filled(written: &Written, grid: &HeightGrid, wade_m: f32) -> Result<Vec<Filled>, String> {
    let mut wet = HashSet::new();
    let mut ponds = Vec::with_capacity(written.ponds.len());
    for pond in &written.ponds {
        let refused = |fault: String| {
            format!(
                "{}: pond {:?} {fault}, then {DRAW_AGAIN}",
                written.drawing, pond.name
            )
        };
        let level_m = pond.level_m.0;
        let cells = fill(grid, Vec2::from(pond.inside), level_m, wade_m).map_err(refused)?;
        if !cells.iter().all(|&cell| wet.insert(cell)) {
            let fault = "meets the water of another; draw them as one, or a dam between them";
            return Err(refused(fault.to_owned()));
        }
        ponds.push(Filled { cells, level_m });
    }
    Ok(ponds)
}

/// The cells of `grid`, each by its lowest node, that water at `level_m` wets when it spreads from
/// `inside`, or why it makes no pond a tank can wade: worded to follow the pond's name, with the repair in
/// the drawing's own terms.
///
/// It spreads over every side with an end under the level. So no outer side of the cells lies over ground
/// the water covers, and land as low behind a ridge stays dry.
fn fill(
    grid: &HeightGrid,
    inside: Vec2,
    level_m: f32,
    wade_m: f32,
) -> Result<Vec<[usize; 2]>, String> {
    if !grid.contains_xz(inside.x, inside.y) {
        return Err("lies off the map; move `at` into it".to_owned());
    }
    let ground_m = grid.height_at(inside.x, inside.y);
    if !level_m.is_finite() || level_m <= ground_m {
        return Err(format!(
            "is dry: at its point the ground is at {ground_m:.2} m and its water at {level_m} m; raise \
             depth_m, or move `at` to the lowest ground behind the dam"
        ));
    }
    let cells = grid.size() as usize - 1;
    let cell = |at: f32| {
        let along = (at + grid.half_extent()) / grid.world_size() * cells as f32;
        (along as usize).min(cells - 1)
    };
    let start = [cell(inside.x), cell(inside.y)];
    let mut met = HashSet::from([start]);
    let mut wet = vec![start];
    let mut deepest_m = 0.0_f32;
    let mut next = 0;
    while let Some(&[i, j]) = wet.get(next) {
        next += 1;
        let sides = [
            ([i, j], [i + 1, j], [0, -1]),
            ([i, j + 1], [i + 1, j + 1], [0, 1]),
            ([i, j], [i, j + 1], [-1, 0]),
            ([i + 1, j], [i + 1, j + 1], [1, 0]),
        ];
        for (one, other, [east, south]) in sides {
            let low_m = grid
                .sample(one[0], one[1])
                .min(grid.sample(other[0], other[1]));
            if low_m >= level_m {
                continue;
            }
            deepest_m = deepest_m.max(level_m - low_m);
            let beyond = (i.checked_add_signed(east))
                .zip(j.checked_add_signed(south))
                .filter(|&(i, j)| i < cells && j < cells);
            let Some((i, j)) = beyond else {
                return Err(format!(
                    "runs off the map's edge at its level, {level_m} m; lower depth_m, or draw the dam \
                     right across the valley"
                ));
            };
            if met.insert([i, j]) {
                wet.push([i, j]);
            }
        }
    }
    if deepest_m > wade_m {
        return Err(format!(
            "is {deepest_m:.2} m deep, and a tank wades {wade_m} m; lower deepest_m"
        ));
    }
    Ok(wet)
}

/// The water of a pond on `grid`: its cells as flat squares at its level, in world space, seen from above.
fn surface(grid: &HeightGrid, Filled { cells, level_m }: &Filled) -> Mesh {
    let mut positions = Vec::new();
    let mut indices = Vec::with_capacity(6 * cells.len());
    let mut vertices = HashMap::new();
    let mut vertex = |i: usize, j: usize| {
        *vertices.entry([i, j]).or_insert_with(|| {
            positions.push([
                node_world_coord(grid, i),
                *level_m,
                node_world_coord(grid, j),
            ]);
            positions.len() as u32 - 1
        })
    };
    for &[i, j] in cells {
        let north = [vertex(i, j), vertex(i + 1, j)];
        let south = [vertex(i, j + 1), vertex(i + 1, j + 1)];
        indices.extend([north[0], south[0], north[1], north[1], south[0], south[1]]);
    }
    let up = vec![[0.0_f32, 1.0, 0.0]; positions.len()];
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, TERRAIN_MESH_USAGE);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, up);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn stand(
    In(ponds): In<Option<Ponds>>,
    terrain_shadow: Res<TerrainShadow>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<PondMaterial>>,
    mut commands: Commands,
) {
    let Some(Ponds(drawn)) = ponds else {
        return; // Land that is not the map's own has none.
    };
    for Drawn { surface, water } in drawn {
        let water = water.bound(&terrain_shadow, &mut images);
        commands.spawn((
            Name::new("Pond"),
            Pond,
            Transform::IDENTITY,
            Mesh3d(meshes.add(surface)),
            MeshMaterial3d(materials.add(water)),
            // Level with its shore, so it has no shadow to cast.
            VisualScope::BAKED_CASTER,
        ));
    }
}

/// The ponds' specimen for the warm-up: one of the map's own. A map with none draws none all match.
fn show_specimen(
    add: On<Add<warm_up::Rig>>,
    ponds: Query<(&Mesh3d, &MeshMaterial3d<PondMaterial>, &VisualScope), With<Pond>>,
    mut commands: Commands,
) {
    if let Some((mesh, water, &scope)) = ponds.iter().next() {
        let group = warm_up::group(&mut commands, add.entity, scope);
        warm_up::show(&mut commands, group, &mesh.0, &water.0);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::ground_types::GroundTypes;
    use crate::headless_test::warm_up::{shown, warm};
    use crate::headless_test::{finish_plugins, headless_shell};
    use crate::render_policy::{self, CameraProfile};
    use crate::terrain_grid::TerrainExtent;
    use crate::warm_up::Rig;

    /// FIXTURE DATA, m: the level of the bowl's water, and what a tank wades.
    const LEVEL: f32 = 0.9;
    const WADE: f32 = 1.0;

    /// FIXTURE: a round bowl in the middle of a 16 m square of 1 m cells, 0 m at its bottom and rising 1
    /// in 4, then changed by `also` at each node's place.
    fn land(also: impl Fn(Vec2, f32) -> f32) -> HeightGrid {
        let mut samples = Vec::new();
        for j in 0..17u8 {
            for i in 0..17u8 {
                let at = Vec2::new(f32::from(i), f32::from(j)) - 8.0;
                samples.push(also(at, 0.25 * at.length()));
            }
        }
        let extent = TerrainExtent {
            world_size_m: 16.0,
            height_offset_m: 0.0,
            height_span_m: 4.0,
        };
        HeightGrid::new(samples.into(), 17, extent)
    }

    /// FIXTURE: a second hollow in [`bowl`], as deep as the bowl, behind ground over [`LEVEL`].
    const HOLLOW: Vec2 = Vec2::new(-6.0, -6.0);

    fn bowl() -> HeightGrid {
        land(|at, height| if at == HOLLOW { 0.0 } else { height })
    }

    /// Ponds at the points `inside`, all at one level, read as a map's are.
    fn water(grid: &HeightGrid, inside: &[[f32; 2]], level_m: f32) -> Result<Vec<Filled>, String> {
        // Not `Fixture`, which a shipped file's reader refuses.
        let pond = |[x, z]: &[f32; 2]| {
            format!(
                r#"(name: "pool", inside: ({x:?}, {z:?}), level_m: ({level_m:?}, Taste("fixture"))),"#
            )
        };
        let ponds: String = inside.iter().map(pond).collect();
        let text = format!(r#"(drawing: "land.toml", ponds: [{ponds}])"#);
        let written = from_shipped_str("ponds.ron", &text)?;
        filled(&written, grid, WADE)
    }

    /// The bowl's pond as a match draws it.
    fn pool() -> Option<Ponds> {
        let grid = bowl();
        let ponds = water(&grid, &[[0.5, 0.5]], LEVEL).expect("a bowl holds water");
        let threads = ComputeTaskPool::get_or_init(TaskPool::default);
        let drawn = ponds.iter().map(|pond| {
            let bank = Bank::round(&grid, &pond.cells, pond.level_m, |_, _| Vec3::ONE, threads);
            Drawn {
                surface: surface(&grid, pond),
                water: Water::new(&Look::shipped(), &bank, Vec3::Y),
            }
        });
        Some(Ponds(drawn.collect()))
    }

    /// Put the bowl's pond into `world`, on land that has none of its own.
    pub(crate) fn stand_one(world: &mut World) {
        stand_anew(world, pool());
    }

    fn vertices(water: &Mesh) -> Vec<Vec3> {
        let positions = water
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|positions| positions.as_float3())
            .expect("a pond has its places");
        positions.iter().copied().map(Vec3::from).collect()
    }

    /// The water ends where the land rises through it, and nowhere else: each edge of the mesh lies over
    /// ground at the level or higher, it faces up, and land as low behind a ridge stays dry. The player
    /// relies on it: an edge over lower ground hangs in the air. Mutants: only the cells wholly under
    /// water; every cell under the level; a face wound the other way.
    #[test]
    fn the_shore_is_where_the_land_cuts_the_water() {
        let grid = bowl();
        let ponds = water(&grid, &[[0.5, 0.5]], LEVEL).expect("a bowl holds water");
        let [pond] = &ponds[..] else {
            panic!("one pond is written, not {}", ponds.len());
        };
        let pond = surface(&grid, pond);
        let places = vertices(&pond);
        let Some(Indices::U32(indices)) = pond.indices() else {
            panic!("a pond's triangles name their corners");
        };
        let (triangles, rest) = indices.as_chunks::<3>();
        assert!(rest.is_empty() && !triangles.is_empty());
        let mut edges = BTreeSet::new();
        for &[a, b, c] in triangles {
            let [p, q, r] = [a, b, c].map(|corner| places[corner as usize]);
            assert!((q - p).cross(r - p).y > 0.0, "{p}, {q}, {r} face down");
            edges.extend([(a, b), (b, c), (c, a)]);
        }
        for &(from, to) in &edges {
            if edges.contains(&(to, from)) {
                continue;
            }
            for end in [from, to].map(|end| places[end as usize]) {
                let ground = grid.height_at(end.x, end.z);
                assert!(ground >= LEVEL, "the water ends at {end} over {ground} m");
            }
        }
        assert!(
            places.iter().all(|place| place.xz() != HOLLOW),
            "the hollow behind the ridge is wet"
        );
    }

    /// The middles of the shipped ponds' wet cells in world XZ, pond by pond; first in each, the cell its
    /// file puts it in.
    pub(crate) fn shipped_cells(grid: &HeightGrid) -> Vec<Vec<Vec2>> {
        let ponds = load(
            &crate::map::tests::shipped_assets(),
            grid,
            Look::shipped().wade_m.0.0,
        );
        (ponds.iter())
            .map(|pond| pond.cells.iter().map(|&cell| middle(grid, cell)).collect())
            .collect()
    }

    fn middle(grid: &HeightGrid, [i, j]: [usize; 2]) -> Vec2 {
        let node = |i, j| Vec2::new(node_world_coord(grid, i), node_world_coord(grid, j));
        node(i, j).midpoint(node(i + 1, j + 1))
    }

    /// A pond's strips cover its wet cells and nothing else. A new tank is kept off the water by them.
    /// Mutants: a run that goes on over dry ground or into the next row; one that ends a cell short.
    #[test]
    fn a_ponds_strips_are_its_wet_cells() {
        let grid = bowl();
        let ponds = water(&grid, &[[0.5, 0.5]], LEVEL).expect("a bowl holds water");
        let [pond] = &ponds[..] else {
            panic!("one pond is written, not {}", ponds.len());
        };
        let strips = strips(&grid, pond.cells.clone());
        for &cell in &pond.cells {
            let at = middle(&grid, cell);
            assert_eq!(strips.iter().filter(|strip| strip.contains(at)).count(), 1);
        }
        let covered: f32 = (strips.iter())
            .map(|strip| strip.size().element_product())
            .sum();
        let wet = pond.cells.len() as f32 * grid.cell_m().powi(2);
        assert!(
            (covered - wet).abs() < 1e-3 * wet,
            "{covered} m², not {wet}"
        );
    }

    /// A pond that cannot stand is refused by its drawing, its name and the repair. Whoever draws a map
    /// relies on it: water over the map's edge, over a tank, under the ground or in another pond is a fault
    /// of the drawing.
    #[test]
    fn a_pond_that_cannot_stand_is_refused_by_name() {
        let notched = land(|at, height| {
            if at.y == 0.0 && at.x > 0.0 {
                0.0
            } else {
                height
            }
        });
        let bowl = bowl();
        for (grid, inside, level_m, why) in [
            (&notched, &[[0.5, 0.5]][..], LEVEL, "off the map's edge"),
            (&bowl, &[[0.5, 0.5]], WADE + 0.1, "deep, and a tank wades"),
            (&bowl, &[[5.5, 0.5]], LEVEL, "is dry"),
            (&bowl, &[[0.5, 0.5]], f32::NAN, "is dry"),
            (&bowl, &[[9.0, 0.5]], LEVEL, "off the map;"),
            (&bowl, &[[0.5, 0.5], [-1.5, 0.5]], LEVEL, "of another"),
        ] {
            let refused = water(grid, inside, level_m).expect_err(why);
            assert!(
                refused.starts_with("land.toml: pond \"pool\" ") && refused.contains(why),
                "{refused}"
            );
        }
    }

    /// The shipped ponds stand, and water that looks slow is: its floor, over 0.2 m deep and within a
    /// degree of level, rolls like the slowest ground the map has. The player picks a way by it. The banks
    /// are not held to it: that ground stays off a slope it would trap a tank on. Mutant: a pond laid over
    /// a field's paint.
    #[test]
    fn the_shipped_ponds_stand_over_the_slowest_ground() {
        let root = crate::map::tests::shipped_assets();
        let grid = crate::terrain_grid::tests::shipped_grid();
        let table = GroundTypes::load_shipped();
        let ground =
            GroundField::load_painted(&crate::map::tests::shipped_manifest(), &root, &table);
        let slowest = crate::terrain_surface::surface()
            .grounds()
            .map(|name| table.get(name).contact().rolling_resistance)
            .into_iter()
            .fold(0.0, f32::max);
        for pond in load(&root, &grid, Look::shipped().wade_m.0.0) {
            for place in vertices(&surface(&grid, &pond)) {
                let deep = place.y - grid.height_at(place.x, place.z) > 0.2;
                if deep && facing(&grid, place.xz()).y > 1.0_f32.to_radians().cos() {
                    let rolls = ground.ground_at(place.xz()).rolling_resistance;
                    assert!(
                        rolls > 0.95 * slowest,
                        "under the water at {place} the bed's rolling resistance is {rolls}, and the \
                         slowest ground's {slowest}"
                    );
                }
            }
        }
    }

    /// The first look at a pond builds no pipeline: its specimen covers it. The player relies on it, as in
    /// `headless_test::warm_up`, whose battle has no pond. Mutant: no observer.
    #[test]
    fn the_warm_up_draws_a_pond_before_the_match_does() {
        let mut app = headless_shell();
        app.init_resource::<TerrainShadow>()
            .init_resource::<Sky>()
            .insert_resource(GroundField::unpainted(&GroundTypes::load_shipped()))
            .add_plugins((render_policy::plugin, plugin))
            .add_systems(Startup, pool.pipe(stand));
        finish_plugins(&mut app);
        let camera = app
            .world_mut()
            .spawn((CameraProfile::Battlefield, Transform::IDENTITY))
            .id();
        app.update();
        app.world_mut().spawn(Rig::fixture());
        app.update();
        let world = app.world_mut();
        let warm = warm(world, camera);
        let drawn = shown(world, camera);
        assert_eq!(drawn.len(), 1, "one pond stands");
        for (_, asked) in drawn {
            assert!(asked.seen, "the player's view draws no pond");
            assert!(
                warm.iter().any(|specimen| specimen.covers(&asked)),
                "no specimen has {asked:?}"
            );
        }
    }
}
