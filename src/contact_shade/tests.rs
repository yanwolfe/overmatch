use super::*;
use crate::headless_test::{finish_plugins, headless_shell};
use crate::tank_slot::Slots;
use crate::vfx::gpu_layout_tests::{assert_read_as_laid, shader, surface_laws};

/// THE SHADER READS THE TABLES AS THEY ARE WRITTEN: every number of a tank's row under its name, and the
/// grid's list where its cells end. Nothing else holds the two declarations together, and one lane off
/// shades every tank by another's numbers. That the law is valid is `tank_dirt`'s test. Mutants: two fields
/// swapped on one side, a cell counted otherwise.
#[test]
fn the_shader_reads_the_tables_as_they_are_written() {
    let mut next = 0.0;
    let mut lane = || {
        next += 1.0;
        next
    };
    let mut lanes = || Vec4::from_array(std::array::from_fn(|_| lane()));
    let mut block = || {
        let [low, size] = [lanes(), lanes()];
        Block {
            low: low.xyz(),
            cells_per_m: low.w,
            size: size.xyz(),
            first_layer: size.w,
        }
    };
    let [hull_sky, turret_sky, ground_sky] = [block(), block(), block()];
    let shown = Shown {
        hull: std::array::from_fn(|_| lanes()),
        turret: std::array::from_fn(|_| lanes()),
        hull_sky,
        turret_sky,
        ground_sky,
        dust: lanes(),
        mud: lanes(),
        wet_mud: lanes(),
        gear: tank_dirt::gear(crate::kind::fixture()),
        bared: 1,
    };
    assert_read_as_laid(&surface_laws(), "Shown", &shown);
    let shader = shader("contact.wesl");
    for said in [
        format!(
            "cells: array<vec2<u32>, {}>,\n    near: array<u32>,",
            ACROSS * ACROSS
        ),
        format!("const ACROSS: u32 = {ACROSS}u;"),
        format!("const CELLS_PER_M: f32 = {:?};", 1.0 / CELL_M),
        format!("vec2<i32>({})", ACROSS - 1),
    ] {
        assert!(shader.contains(&said), "contact.wesl lacks {said}");
    }
}

/// EACH PART ASKS THE BLOCK BAKED FOR IT, in the frame it was baked in: what rides the turret the turret's,
/// the rest of the tank the hull's, and the floor the ground's. Else a turret wears the shade of the belts.
/// A bared tank's parts ask none, or they wear the shade of armour that is not there. Mutants: two blocks
/// laid, or asked for, the other way round; the bared tank's lane written and not read.
#[test]
fn each_part_asks_the_block_baked_for_it() {
    // Fixture: blocks told apart by their low corners.
    let block =
        |low: f32| format!("(low_m: ({low}, 0, 0), cell_m: 1, cells: (1, 1, 1), first_layer: 4)");
    let [hull, turret, ground] = [1.0, 2.0, 3.0].map(block);
    let year: Year = ron::from_str(&format!(
        r#"(sources: "", open_sha: "", seams_sha: "", hull: {hull}, turret: {turret}, ground: {ground})"#
    ))
    .expect("the fixture reads");
    let blocks = KindBlocks::new(crate::kind::fixture(), &year, 100);
    let laid = [blocks.hull, blocks.turret, blocks.ground];
    assert_eq!(laid.map(|block| block.low.x), [1.0, 2.0, 3.0]);
    assert_eq!(laid.map(|block| block.first_layer), [104.0; 3]);
    let shader = shader("contact.wesl");
    let frame = "contact_table.tanks[slot]";
    for said in [
        format!(
            "if slot == 0u || {frame}.bared != 0u {{\n        return 1.0;\n    }}\n    if rides_turret {{"
        ),
        format!("let turret = {frame}.turret_sky;\n        return open_in(turret, {frame}.turret,"),
        format!("let hull = {frame}.hull_sky;\n    return open_in(hull, {frame}.hull,"),
        format!("if rides_turret {{\n        return sky_in({frame}.turret_sky,"),
        format!("}}\n    return sky_in({frame}.hull_sky,"),
        format!("let ground = {frame}.ground_sky;\n    return open_in(ground, {frame}.hull,"),
    ] {
        assert!(shader.contains(&said), "contact.wesl lacks {said}");
    }
}

/// The slots `grid` names for the ground at `place`, found as the shader finds them.
fn named(grid: &[u32], place: Vec2) -> &[u32] {
    let cell = (place / CELL_M).floor().as_ivec2() & IVec2::splat(ACROSS as i32 - 1);
    let cell = cell.y as usize * ACROSS + cell.x as usize;
    let (cells, near) = grid.split_at(ACROSS * ACROSS * 2);
    let [start, count] = [0, 1].map(|word| cells[cell * 2 + word] as usize);
    &near[start..][..count]
}

/// GROUND THAT TANKS DARKEN NAMES EVERY ONE OF THEM, turned and tilted, over the seam where the cells repeat
/// and in any slot, and ground well past a tank does not name it: the first is a hard edge across the shade,
/// the second every pixel of the map asking every tank. Mutants: a square touched by a corner alone left out,
/// a wrap that drops the sign, a cell that names the first or the last of its tanks alone, one that starts
/// where its neighbour does.
#[test]
fn the_grid_names_every_tank_that_darkens_its_ground() {
    let ground = Aabb3d::new(Vec3::new(0.1, -0.2, 0.4), Vec3::new(5.0, 1.8, 6.6)); // Fixture.
    let half = Vec3::from(ground.half_size());
    let past = half.length() + CELL_M * std::f32::consts::SQRT_2;
    for turn in 0..24 {
        let step = turn as f32;
        // A crowd whose shades lie over one another, by its slots.
        let crowd: Vec<(usize, GlobalTransform)> = (0..)
            .zip([1, 127, 128, 16_383])
            .map(|(nth, slot)| {
                let nth = nth as f32;
                let stands = Transform::from_xyz(
                    -262.0 + step + nth * 3.5,
                    30.0,
                    255.0 - step * 23.0 - nth * 2.0,
                );
                let turned = Quat::from_euler(EulerRot::YXZ, (step + nth) * 0.7, step * 0.02, -0.3);
                (slot, stands.with_rotation(turned).into())
            })
            .collect();
        let mut near = Vec::new();
        for (slot, hull) in crowd.iter().rev() {
            near.extend(cells_under(hull, &ground).map(|cell| (cell, *slot)));
        }
        let grid = grid(&mut near);
        for (slot, hull) in &crowd {
            let names = |place: Vec2| named(&grid, place).contains(&(*slot as u32));
            let stands =
                |share: Vec3| hull.transform_point(Vec3::from(ground.center()) + half * share);
            for (x, z) in (-10..=10).flat_map(|x| (-10..=10).map(move |z| (x, z))) {
                let share = Vec3::new(x as f32, 0.0, z as f32) / 10.0;
                for height in [-1.0, 1.0] {
                    let place = stands(share.with_y(height)).xz();
                    assert!(names(place), "slot {slot}, {place}");
                }
            }
            for way in 0..16 {
                let way = Vec2::from_angle(way as f32 * std::f32::consts::TAU / 16.0);
                let place = stands(Vec3::ZERO).xz() + way * past;
                assert!(!names(place), "slot {slot}, {place}");
            }
        }
    }
}

/// THE SHADE IS WHERE THE FRAME DRAWS THE TANK, its turret's with its turret, and a tank that is not
/// drawn leaves none on the ground: else the shade trails every tank that drives, or gives away one the
/// player cannot see. A tank of no match, the Garage's or the x-ray's, stands on no battlefield. Its own
/// row stays all the while, for the floor under the Garage's armour asks it, and is not sent again while the
/// tank stands: a match fills with tanks that do. Mutants: the table written before the poses settle; the
/// cells written for all; every row written every frame.
#[test]
fn a_drawn_tank_darkens_the_ground_this_frame_stands_it_on() {
    let mut app = headless_shell();
    app.insert_resource(Looks::unmade()).add_plugins(plugin);
    finish_plugins(&mut app);
    let kind = crate::kind::shipped_kinds().next().expect("a tank ships");
    let dirt = Dirt::of(kind).soaked(0.5);
    let world = app.world_mut();
    let mut show = |match_tank: bool| {
        let shown = world.resource::<Looks>().view(kind);
        let slot = world.resource_mut::<Slots>().take();
        let index = slot.index();
        let pose = (Transform::default(), Visibility::Inherited);
        let tank = world.spawn((shown, slot, dirt, pose)).id();
        if match_tank {
            world.entity_mut(tank).insert(Tank);
        }
        let turret = (Transform::from_xyz(0.0, 1.5, -0.3), ChildOf(tank));
        let turret = world.spawn((TurretNode { tank }, turret)).id();
        (index, tank, turret)
    };
    let (slot, tank, turret) = show(true);
    let (other_slot, other, _) = show(false);
    app.update();

    let stands = Transform::from_xyz(120.0, 7.0, -40.0).with_rotation(Quat::from_rotation_y(0.7));
    let away = Transform::from_xyz(-90.0, 0.0, 60.0);
    app.world_mut().entity_mut(tank).insert(stands);
    app.world_mut().entity_mut(other).insert(away);
    let turned = Transform::from_xyz(0.0, 1.5, -0.3).with_rotation(Quat::from_rotation_y(1.0));
    app.world_mut().entity_mut(turret).insert(turned);
    app.update();
    let near = |app: &App, place: Vec3| -> Vec<u32> {
        let buffers = app.world().resource::<Assets<ShaderBuffer>>();
        let grid = (buffers.get(&GRID)).and_then(ShaderBuffer::cast_slice);
        named(grid.expect("the grid is laid"), place.xz()).to_vec()
    };
    assert_eq!(near(&app, stands.translation), [slot as u32]);
    assert!(near(&app, away.translation).is_empty());
    let mut table = app.world_mut().resource_mut::<SlotTable<Shown>>();
    let row = *table.said(slot);
    assert_eq!(table.take_written(), [0, slot, other_slot]);
    // A point of each frame, found again from where the world has it.
    let at = Vec3::new(1.0, 0.5, -2.0);
    let found =
        |rows: [Vec4; 3], place: Vec3| Vec3::from_array(rows.map(|row| row.dot(place.extend(1.0))));
    let hull = found(row.hull, stands.transform_point(at));
    assert!(hull.distance(at) < 1e-3, "the hull's frame: {hull}");
    let on_turret = found(row.turret, (stands * turned).transform_point(at));
    assert!(on_turret.distance(at) < 1e-3, "the turret's: {on_turret}");
    assert!(dirt.lies()[2].w > 0.0, "fixture: mud, half of it wet");
    assert_eq!([row.dust, row.mud, row.wet_mud], dirt.lies());
    assert_eq!(row.gear, tank_dirt::gear(kind));

    app.world_mut().entity_mut(tank).insert(Visibility::Hidden);
    app.update();
    assert!(near(&app, stands.translation).is_empty());
    let mut table = app.world_mut().resource_mut::<SlotTable<Shown>>();
    assert!(table.take_written().is_empty());
}

/// EACH KIND READS ITS OWN PICTURE, whatever the sizes beside it: the texels it was baked with stand
/// where its blocks say. Mutant: a row or a layer laid by the widest picture's size, which smears one
/// tank's shade over the next.
#[test]
fn pictures_of_unlike_size_stack_whole() {
    let of = |size: UVec3, first: u8| {
        let texels = size.element_product() as u8;
        Image::new(
            Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: size.z,
            },
            TextureDimension::D3,
            (0..texels).flat_map(|texel| [first + texel; 4]).collect(),
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::default(),
        )
    };
    let pictures = [(UVec3::new(2, 3, 2), 1), (UVec3::new(4, 1, 1), 100)];
    let stack = stacked(&pictures.map(|(size, first)| of(size, first)));
    let texel = |at: UVec3| {
        let at = (at.z * stack.height() + at.y) * stack.width() + at.x;
        stack.data.as_ref().expect("texels")[at as usize * 4]
    };
    let mut layer = 0;
    for (size, first) in pictures {
        for (z, (y, x)) in (0..size.z)
            .flat_map(|z| (0..size.y).flat_map(move |y| (0..size.x).map(move |x| (z, (y, x)))))
        {
            let baked = first + ((z * size.y + y) * size.x + x) as u8;
            assert_eq!(texel(UVec3::new(x, y, layer + z)), baked);
        }
        layer += size.z;
    }
}
