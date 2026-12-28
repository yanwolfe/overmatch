use super::look::TALLEST_M;
use super::look::tests::says;
use super::table::{STEEPEST, TILE_M};
use super::*;
use crate::headless_test::warm_up::{shown, warm};
use crate::headless_test::{finish_plugins, headless_shell};
use crate::render_policy::{self, CameraProfile};
use crate::terrain_blend::{TerrainBlend, TerrainBlendParams, mask_map};
use crate::terrain_grid::{RowOrder, TerrainExtent};
use crate::vfx::gpu_layout_tests::{rust_lanes, shader, wgsl_lanes};
use crate::warm_up::Rig;

/// FIXTURE DATA: a square of land, m, one slope to the east and the south: its height in the middle, m, and
/// its climb, rise over run.
const SIDE_M: f32 = 64.0;
const MIDDLE_M: f32 = 13.0;
const CLIMB: Vec2 = Vec2::new(0.25, -0.125);
/// FIXTURE: its heights a side.
const NODES: u16 = 5;
/// FIXTURE: the spots a side of its picture, 2 m each.
const SPOTS: usize = 32;
/// FIXTURE: the pupil of a view through a sight.
const SIGHT: Pupil = Pupil {
    width_m: 0.02,
    past_m: 5.0,
};

fn height_at(at: Vec2) -> f32 {
    MIDDLE_M + CLIMB.dot(at)
}

/// FIXTURE: the west half of the land grows straw and the east half is bare. The picture, its rows running
/// toward `rows`, is full of tall straw in the north and of short straw in the south, on both.
struct Field {
    grid: HeightGrid,
    ground: GroundField,
    lanes: TerrainBlendParams,
    picture: Vec<u8>,
}

impl Field {
    fn new(rows: RowOrder) -> Self {
        let extent = TerrainExtent {
            world_size_m: SIDE_M,
            height_offset_m: 0.0,
            height_span_m: 30.0,
        };
        let mask = (0..64 * 64)
            .map(|texel| if texel % 64 < 32 { Vec3::X } else { Vec3::ZERO })
            .collect();
        let node = |i: u16| SIDE_M * (f32::from(i) / f32::from(NODES - 1) - 0.5);
        let heights: Vec<f32> = (0..NODES)
            .flat_map(|z| (0..NODES).map(move |x| height_at(Vec2::new(node(x), node(z)))))
            .collect();
        let picture = (0..SPOTS)
            .flat_map(|row| {
                let north = (row < SPOTS / 2) == (rows == RowOrder::TowardPositiveZ);
                let spot = if north {
                    [255, 255, 100, 0]
                } else {
                    [0, 0, 100, 255]
                };
                [spot; SPOTS]
            })
            .flatten()
            .collect();
        Self {
            grid: HeightGrid::new(heights.into(), NODES.into(), extent),
            ground: GroundField::fixture_mask(UVec2::splat(64), SIDE_M, mask),
            lanes: TerrainBlendParams {
                mask_map: mask_map(extent, rows),
                // The mask's first channel grows straw, from half of it on.
                tufted: Vec4::Y,
                pattern: Vec4::new(0.4, 0.6, 0.0, 0.0),
                ..default()
            },
            picture,
        }
    }

    fn table(&self, look: &Look) -> Table {
        let land = Land {
            grid: &self.grid,
            ground: &self.ground,
            lanes: &self.lanes,
            picture: &self.picture,
            spots: SPOTS,
            says: &says(),
            look,
        };
        land.table(ComputeTaskPool::get_or_init(TaskPool::default))
    }
}

/// Stand the fixture's straw in `world`, on the ground that is drawn there.
pub(crate) fn stand_one(world: &mut World) {
    let look = Look::shipped();
    let ground = world
        .query::<&MeshMaterial3d<TerrainMaterial>>()
        .iter(world)
        .next()
        .expect("the ground is drawn")
        .0
        .clone();
    let grown = Grown {
        table: Field::new(RowOrder::TowardPositiveZ).table(&look),
        // Of no weather's colour.
        lanes: look.lanes(&says(), Vec3::ONE),
        look,
        ground,
    };
    world
        .run_system_cached_with(stand, Some(grown))
        .expect("a world that is drawn has what straw is made with");
}

/// Hold the straw that stands in `world` to its ground: the tufts lie flat where the ground shows tracks, and
/// both have the colour that `weather` leaves.
pub(crate) fn assert_follows(world: &World, weather: GroundWeather) {
    let grass = world.resource::<Grass>();
    let ground = &(world.resource::<Assets<TerrainMaterial>>())
        .get(&grass.ground)
        .expect("the straw holds its ground's material")
        .extension;
    let tufts = &(world.resource::<Assets<TuftMaterial>>())
        .get(&grass.material)
        .expect("the straw holds its material")
        .extension;
    assert_eq!(tufts.prints, ground.prints_world);
    assert_eq!(tufts.lanes.print_world, ground.params.print_world);
    let mut due = ground.straw_lanes;
    grass
        .look
        .colour(&mut due, soil(world.resource::<MapManifest>(), weather));
    for (whose, lanes) in [("ground", ground.straw_lanes), ("tufts", tufts.lanes.straw)] {
        assert_eq!(
            [lanes.grey, lanes.dry, lanes.bleached],
            [due.grey, due.dry, due.bleached],
            "the {whose}'s straw"
        );
    }
}

/// A drawn world of a player's view over the fixture's straw, and the view.
fn field() -> (App, Entity) {
    let mut app = headless_shell();
    app.init_resource::<TerrainShadow>()
        .init_resource::<Sky>()
        .insert_resource(GroundField::unpainted(&GroundTypes::load_shipped()))
        .add_plugins((render_policy::plugin, crate::terrain_blend::plugin, plugin));
    finish_plugins(&mut app);
    let world = app.world_mut();
    let ground = world
        .resource_mut::<Assets<TerrainMaterial>>()
        .add(TerrainMaterial {
            base: default(),
            extension: TerrainBlend::blank(),
        });
    let tile = world.resource_mut::<Assets<Mesh>>().add(Plane3d::default());
    world.spawn((
        Mesh3d(tile),
        MeshMaterial3d(ground),
        VisualScope::BAKED_CASTER,
    ));
    stand_one(world);
    let view = (PlayerView, CameraProfile::Battlefield, Transform::IDENTITY);
    let view = world.spawn(view).id();
    app.update();
    (app, view)
}

/// THE TABLE IS WHAT THE PICTURE SAYS: as many tufts as it asks for, tall ones and short ones where it has
/// them, on the ground, and none on bare earth, whichever way the picture's rows run; and as many and as high
/// on the mean as the ground's paint takes them for. The first of a pile, which stand when it is far off,
/// come from all over its tile, and its record says which they are and of which sort. The player relies on it:
/// else straw stands on a road or on the wrong side of the map, a tile empties from one side, or straw grows as
/// it turns into paint. Mutants: the rows' order left out; the ground under a tuft not asked; ranks in the order
/// the tufts are made in; the bunches' gain left out of the paint's height; a record's words swapped, or the bit
/// of its sort turned round.
#[test]
fn the_table_is_what_the_picture_says() {
    let look = Look::shipped();
    let says = says();
    let paint = look.lanes(&says, Vec3::ONE).full;
    for rows in [RowOrder::TowardPositiveZ, RowOrder::TowardNegativeZ] {
        let Table { tufts, piles } = Field::new(rows).table(&look);
        let mut counts = [0.0_f32; 2];
        let mut heights_m = [0.0_f32; 2];
        let mut next = 0;
        for pile in &piles.all {
            let sort = usize::from(pile.sort == Sort::Short);
            assert_eq!(pile.first, next, "piles follow each other");
            next += pile.count;
            // As `tuft_mesh.wesl` reads its `Pile`.
            let [first_tuft, count_and_sort] = pile.record();
            assert_eq!(
                [first_tuft, count_and_sort >> 1, count_and_sort & 1],
                [pile.first, pile.count, sort as u32],
                "{pile:?}"
            );
            let mut first = [false; 4];
            let mut rank_before = 0.0;
            let records = &tufts[pile.first as usize..][..pile.count as usize];
            for (i, &[place, ground_m, _, grows]) in records.iter().enumerate() {
                // As `unpacked` reads them (`the_shader_reads_a_tuft_as_it_is_written`).
                let share = |high: u32, low: u32| (high << 8 | low) as f32 / 65535.0;
                let [x0, x1, z0, z1] = place.to_le_bytes().map(u32::from);
                let [height, _, rank0, rank1] = grows.to_le_bytes().map(u32::from);
                let tile = Vec2::splat(f32::from(TILE_M));
                let at = pile.tile + (2.0 * Vec2::new(share(x1, x0), share(z1, z0)) - 0.5) * tile;
                let height = height as f32 / 255.0 * f32::from(TALLEST_M);
                let rank = share(rank1, rank0);
                let stands = Vec3::new(at.x, f32::from_bits(ground_m), at.y);

                assert!((stands.y - height_at(at)).abs() < 0.001, "{stands}");
                assert!(
                    at.abs().max_element() <= 0.5 * SIDE_M,
                    "{at} is off the land"
                );
                assert!(at.x < 1.0, "straw on bare earth at {at}");
                // It strays from its spot, and no farther than its bunch.
                let north = if pile.sort == Sort::Tall { at.y } else { -at.y };
                assert!(north < 4.0, "{:?} straw at {at}", pile.sort);
                let tallest_m = match pile.sort {
                    Sort::Tall => look.bunches.gain(0.0, 1.0) * says.tall_m.0.0,
                    Sort::Short => says.short_m.0.high,
                };
                assert!(height > 0.0 && height < tallest_m + 0.004, "{height} m");
                heights_m[sort] += height;
                assert!(
                    rank_before < rank && rank < 1.0,
                    "{rank} after {rank_before}"
                );
                rank_before = rank;
                assert_eq!(pile.distance_m(stands), 0.0, "its pile's box holds it");
                if i < 64 {
                    let quarter = at.cmpgt(pile.tile + 0.5 * tile);
                    first[usize::from(quarter.x) + 2 * usize::from(quarter.y)] = true;
                }
            }
            // On a whole tile of grass.
            if pile.count > 150 && pile.tile.x < -f32::from(TILE_M) {
                assert_eq!(first, [true; 4], "{pile:?}");
            }
            counts[sort] += pile.count as f32;
        }
        assert_eq!(next as usize, tufts.len());
        // A quarter of the land each, but what strays off it or onto the bare half.
        let quarter = 0.25 * SIDE_M * SIDE_M;
        for (sort, [per_m2, height_m]) in [[paint.x, paint.y], [paint.z, paint.w]]
            .into_iter()
            .enumerate()
        {
            let (count, asked) = (counts[sort], per_m2 * quarter);
            assert!(
                count > 0.85 * asked && count < 1.05 * asked,
                "{count} of {asked}, rows {rows:?}"
            );
            let mean_m = heights_m[sort] / count;
            assert!(
                (mean_m - height_m).abs() < 0.02 * height_m,
                "{mean_m} m, painted {height_m} m"
            );
        }
    }
}

/// THE SHADER READS A TUFT AS IT IS WRITTEN: where it stands, how the ground climbs under it, the picture's tone
/// and share, the way it lies, its height and its rank. The player relies on it: else straw floats, stands in
/// rows or has another field's colour. Mutants: a scale, or the order of two parts, changed on one side.
#[test]
fn the_shader_reads_a_tuft_as_it_is_written() {
    let look = Look::shipped();
    let says = says();
    let Table { tufts, piles } = Field::new(RowOrder::TowardPositiveZ).table(&look);
    // A tile of tall straw and one of short, away from the edge, where the fixture's climb ends.
    for (sort, tile, [least_m, tallest_m]) in [
        (
            Sort::Tall,
            Vec2::new(-16.0, -16.0),
            [look.bunches.gain(1.0, 0.0), look.bunches.gain(0.0, 1.0)]
                .map(|gain| gain * says.tall_m.0.0),
        ),
        (
            Sort::Short,
            Vec2::new(-16.0, 8.0),
            [says.short_m.0.low, says.short_m.0.high],
        ),
    ] {
        let pile = (piles.all.iter())
            .find(|pile| pile.sort == sort && pile.tile == tile)
            .expect("the fixture grows straw there");
        let records: Vec<String> = tufts[pile.first as usize..][..64]
            .iter()
            .map(|&[place, ground_m, lie, grows]| {
                let ground_m = f32::from_bits(ground_m);
                format!("Tuft({place}u, {ground_m:?}, {lie}u, {grows}u)")
            })
            .collect();
        let body = format!(
            "var tufts = array({});
    for (var i = 0u; i < 64u; i++) {{
        let tuft = unpacked(tufts[i], {TILE_M}.0, {TALLEST_M}.0, {STEEPEST}.0);
        result[3u * i] = vec4(tuft.at, tuft.height);
        result[3u * i + 1u] = vec4(tuft.climb, tuft.lay);
        result[3u * i + 2u] = vec4(tuft.tone, tuft.share, tuft.rank, 0.0);
    }}",
            records.join(", ")
        );
        let read = crate::terrain_blend::relief_tests::evaluate(
            &shader("straw.wesl"),
            &body,
            &default(),
            1,
            &[0, 0],
            3 * 64,
        );
        // The way the straw lies at each spot whose middle is on the tile.
        let spot_m = SIDE_M / SPOTS as f32;
        let lays: Vec<Vec2> = (0..16u8)
            .map(|i| Vec2::new(f32::from(i % 4), f32::from(i / 4)))
            .map(|spot| look.lay.turns(tile + (spot + 0.5) * spot_m))
            .map(|turns| Vec2::from_angle(std::f32::consts::TAU * turns))
            .collect();
        for (i, tuft) in read.as_chunks::<12>().0.iter().enumerate() {
            let [
                x,
                y,
                z,
                height_m,
                east,
                south,
                lies_x,
                lies_z,
                tone,
                share,
                rank,
                _,
            ] = *tuft;
            let near = |read: f32, written: f32, by: f32| (read - written).abs() < by;
            let at = tile + Vec2::new(x, z);
            assert!(near(y, height_at(at), 0.001), "{at} at {y} m");
            assert!(
                near(east, CLIMB.x, 0.01) && near(south, CLIMB.y, 0.01),
                "{east} {south}"
            );
            let lies = Vec2::new(lies_x, lies_z);
            assert!(
                lays.iter().any(|lay| lay.distance(lies) < 0.02),
                "{lies} is none of {lays:?}"
            );
            assert!(
                (least_m - 0.004..tallest_m + 0.004).contains(&height_m),
                "{height_m} m"
            );
            assert!(near(tone, 100.0 / 128.0, 1e-4), "{tone}");
            assert_eq!(share, 1.0);
            let ranked = (i as f32 + 0.5) / pile.count as f32;
            assert!(near(rank, ranked, 1e-4), "{rank}, not {ranked}");
        }
    }
}

/// Neither the engine nor the compiler holds the shader to the fields it is given. Mutant: two of them
/// swapped on one side.
#[test]
fn the_shader_reads_the_records_the_table_writes() {
    let source = shader("tuft_mesh.wesl");
    let fields = |source: &str, name: &str| -> Vec<String> {
        let lanes = wgsl_lanes(source, name).into_iter();
        lanes.map(|(field, ty)| format!("{field}: {ty}")).collect()
    };
    assert_eq!(
        fields(&shader("straw.wesl"), "Tuft"),
        ["place: u32", "ground_m: f32", "lie: u32", "grows: u32"]
    );
    assert_eq!(
        fields(&source, "Pile"),
        ["first: u32", "count_and_sort: u32"]
    );
    let lanes: Vec<String> = (wgsl_lanes(&source, "TuftLanes").into_iter())
        .map(|(lane, _)| lane)
        .collect();
    assert_eq!(rust_lanes(&TuftLanes::default()), lanes);
}

/// THE SIGHT DRAWS NO TUFTS, and the ground is told, so that it paints them all; back outside they stand
/// again. The player relies on it: a gunner looks through straw that is not there for anyone else, or over a
/// bare field that has some. Mutants: the sight's pupil not read; the ground not told.
#[test]
fn the_sight_leaves_all_straw_to_the_ground() {
    let (mut app, view) = field();
    for (pupil, tufts) in [
        (Pupil::PINHOLE, true),
        (SIGHT, false),
        (Pupil::PINHOLE, true),
    ] {
        app.world_mut().entity_mut(view).insert(pupil);
        app.update();
        let world = app.world_mut();
        // Beside the ground's own tile.
        assert_eq!(shown(world, view).len() > 1, tufts, "{pupil:?}");
        let grass = world.resource::<Grass>();
        let ground = world
            .resource::<Assets<TerrainMaterial>>()
            .get(&grass.ground)
            .expect("the straw holds its ground's material");
        let told = ground.extension.straw_lanes.strip.w;
        assert_eq!(told, f32::from(u8::from(tufts)), "{pupil:?}");
    }
}

/// THE STRAW FOLLOWS THE EYE: wherever it goes, and back out of the sight, each pile that has a tuft standing
/// from there is drawn with room for all of them, and none that is out of reach. The player relies on it:
/// else straw stands only where the match began, is thin at the tank's own feet, or every pile the tank ever
/// passed is still paid for. Mutants: the eye looked from once; a pile never taken down; its batch never
/// changed, or half as large; the last tuft that stands not counted; the piles near by looked for a tile short;
/// the look missed on leaving the sight.
#[test]
fn the_straw_follows_the_eye() {
    let (mut app, view) = field();
    // Over the fixture's tall straw, then half way out of its reach, past it, and where only part of it stands.
    let over = Vec3::new(-12.0, height_at(Vec2::splat(-12.0)), -12.0);
    let far_m = Look::shipped().farthest_m();
    for (eye, pupil) in [
        (over, Pupil::PINHOLE),
        (over + 0.5 * far_m * Vec3::X, Pupil::PINHOLE),
        (over + 2.0 * far_m * Vec3::Z, Pupil::PINHOLE),
        (over, SIGHT),
        (over + 0.95 * far_m * Vec3::Z, Pupil::PINHOLE),
        (over, Pupil::PINHOLE),
    ] {
        let at = Transform::from_translation(eye);
        app.world_mut().entity_mut(view).insert((at, pupil));
        app.update();
        if pupil != Pupil::PINHOLE {
            continue;
        }
        let world = app.world_mut();
        let drawn: HashMap<usize, Handle<Mesh>> = world
            .query::<(&MeshTag, &Mesh3d)>()
            .iter(world)
            .map(|(tag, batch)| (tag.value as usize, batch.0.clone()))
            .collect();
        let grass = world.resource::<Grass>();
        for (at, pile) in grass.piles.all.iter().enumerate() {
            let off_m = pile.distance_m(eye);
            // The tufts whose ranks the share that stands has not fallen to, as the shader asks each of them.
            let standing = |off_m: f32| {
                let share = grass.look.thinning(pile.sort).standing(off_m);
                let ranks = (0..pile.count).map(|i| (i as f32 + 0.5) / pile.count as f32);
                ranks.filter(|rank| *rank < share).count() as u32
            };
            let batch = drawn.get(&at).map(|batch| {
                let mut cuts = grass.batches.iter();
                let (cut, _) =
                    (cuts.find(|(_, mesh)| *mesh == batch)).expect("a batch has its cut");
                cut.tufts
            });
            let due = standing(off_m);
            assert!(
                batch.unwrap_or(0) >= due,
                "{pile:?} is drawn with {batch:?} of the {due} tufts that stand from {eye}"
            );
            if standing(off_m - STEP_M) == 0 {
                assert!(batch.is_none(), "{pile:?} is still drawn from {eye}");
            }
        }
        assert_eq!(drawn.is_empty(), eye.z > far_m, "from {eye}");
    }
}

/// The first look at straw builds no pipeline: its specimen covers every batch. The player relies on it, as in
/// `headless_test::warm_up`, whose battle has no straw. Mutants: no observer; a batch with another vertex
/// layout than the rest.
#[test]
fn the_warm_up_draws_the_straw_before_the_match_does() {
    let (mut app, view) = field();
    app.world_mut().spawn(Rig::fixture());
    app.update();
    let world = app.world_mut();
    let warm = warm(world, view);
    let drawn = shown(world, view);
    assert!(drawn.len() > 1, "straw stands on the ground");
    for (_, asked) in drawn {
        assert!(asked.seen, "the player's view draws none of it");
        assert!(
            warm.iter().any(|specimen| specimen.covers(&asked)),
            "no specimen has {asked:?}"
        );
    }
}
