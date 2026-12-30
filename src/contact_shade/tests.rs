use super::*;
use crate::headless_test::{finish_plugins, headless_shell};
use crate::tank_slot::Slots;

/// The bytes of a [`Record`].
const RECORD_BYTES: usize = size_of::<Record>();

/// THE SHADER READS THE TABLE AS IT IS WRITTEN: the law is valid WGSL, and each part of its `Contact`
/// starts where this module writes it. Nothing else holds the two declarations together, and one lane
/// off shades every tank by another's numbers. The light's half is Bevy's to compile.
#[test]
fn the_shader_reads_the_table_as_it_is_written() {
    use wgpu::naga;

    let shader = crate::vfx::gpu_layout_tests::shader("contact.wesl");
    let at = shader.find("struct Tank {").expect("the table's structs");
    let (law, _) = (shader[at..].split_once("fn under_sky")).expect("the light's half");
    let source = law.replace("@group(MATERIAL_BIND_GROUP)", "@group(0)");
    let module = naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .expect("the law validates");

    // Each member's place, then the size of the whole, in bytes.
    let laid = |name: &str| -> Vec<(String, usize)> {
        let (_, found) = (module.types.iter())
            .find(|(_, ty)| ty.name.as_deref() == Some(name))
            .expect("the shader declares it");
        let naga::TypeInner::Struct { members, span } = &found.inner else {
            panic!("{name} is a struct");
        };
        let member = |member: &naga::StructMember| {
            let name = member.name.clone().expect("a member has a name");
            (name, member.offset as usize)
        };
        let whole = ("whole".to_owned(), *span as usize);
        members.iter().map(member).chain([whole]).collect()
    };
    let records = |parts: &[(&str, usize)]| -> Vec<(String, usize)> {
        let part = |&(name, at): &(&str, usize)| (name.to_owned(), at * RECORD_BYTES);
        parts.iter().map(part).collect()
    };
    let tank = laid("Tank");
    assert_eq!(
        tank[..3],
        records(&[("hull", 0), ("turret", 3), ("blocks", 6)])
    );
    assert_eq!(tank[3], ("bared".to_owned(), 6 * RECORD_BYTES + 4));
    assert_eq!(tank[4], ("wet".to_owned(), 6 * RECORD_BYTES + 8));
    assert_eq!(
        tank[5..],
        records(&[
            ("dust", 7),
            ("mud", 8),
            ("gear", GEAR_AT),
            ("whole", TANK_RECORDS)
        ])
    );
    let gear = laid("Gear");
    let lanes = |record: usize, lane: usize| record * RECORD_BYTES + lane * 4;
    for (member, (name, at)) in gear.iter().zip([
        ("turret", 0),
        ("middle_z", lanes(0, 3)),
        ("line", lanes(1, 0)),
        ("middle_x", lanes(5, 0)),
        ("half_width", lanes(5, 1)),
        ("top", lanes(5, 2)),
        ("half_length", lanes(5, 3)),
        ("outer", lanes(6, 0)),
        ("inner", lanes(6, 1)),
        ("ground", lanes(6, 2)),
        ("whole", lanes(tank_dirt::GEAR_RECORDS, 0)),
    ]) {
        assert_eq!(*member, (name.to_owned(), at));
    }
    let block = laid("Block");
    assert_eq!(block[0], ("low".to_owned(), 0));
    assert_eq!(block[1], ("cells_per_m".to_owned(), 12));
    assert_eq!(block[2], ("size".to_owned(), 16));
    assert_eq!(block[3], ("first_layer".to_owned(), 28));
    assert_eq!(block[4], ("whole".to_owned(), BLOCK_RECORDS * RECORD_BYTES));
    assert_eq!(
        laid("Contact")[..3],
        records(&[("cells", 0), ("tanks", TANKS_AT), ("blocks", BLOCKS_AT)])
    );
    for said in [
        format!("const ACROSS: u32 = {ACROSS}u;"),
        format!("const CELLS_PER_M: f32 = {:?};", 1.0 / CELL_M),
        format!("vec2<i32>({})", ACROSS - 1),
    ] {
        assert!(source.contains(&said), "contact.wesl lacks {said}");
    }
}

/// EACH PART ASKS THE BLOCK BAKED FOR IT, in the frame it was baked in, whichever kinds are laid before its
/// own: what rides the turret the turret's, the rest of the tank the hull's, and the floor the ground's.
/// Else a turret wears the shade of the belts. A bared tank's parts ask none, or they wear the shade of
/// armour that is not there. Mutants: two blocks laid, or asked for, the other way round; the bared tank's
/// lane written and not read.
#[test]
fn each_part_asks_the_block_baked_for_it() {
    // Fixture: blocks told apart by their low corners.
    let block =
        |low: f32| format!("(low_m: ({low}, 0, 0), cell_m: 1, cells: (1, 1, 1), first_layer: 0)");
    let lows = [1.0, 2.0, 3.0];
    let [hull, turret, ground] = lows.map(block);
    let year: Year = ron::from_str(&format!(
        r#"(sources: "", open_sha: "", seams_sha: "", hull: {hull}, turret: {turret}, ground: {ground})"#
    ))
    .expect("the fixture reads");
    let mut shade = ContactShade {
        kinds: Vec::new(),
        empty: vec![Record::default(); BLOCKS_AT],
    };
    let kind = crate::kind::shipped_kinds().next().expect("a tank ships");
    for _ in 0..2 {
        shade.add(kind, &year, 0);
    }
    let first = BLOCKS_AT + shade.kinds[1].first as usize * BLOCK_RECORDS;
    let [hull, turret, ground] = lows.map(|low| {
        (shade.empty[first..].iter().step_by(BLOCK_RECORDS))
            .position(|block| block[0] == low.to_bits())
            .expect("each is laid")
    });
    assert_eq!(hull, 0, "a tank's record names its hull's");
    let shader = crate::vfx::gpu_layout_tests::shader("contact.wesl");
    let frame = "contact_table.tanks[slot]";
    for said in [
        format!(
            "if slot == 0u || {frame}.bared != 0u {{\n        return 1.0;\n    }}\n    let hull = {frame}.blocks;"
        ),
        format!("if rides_turret {{\n        return open_in(hull + {turret}u, {frame}.turret,"),
        format!("return sky_in(hull + select(0u, {turret}u, rides_turret),"),
        format!("    return open_in(hull, {frame}.hull,"),
        format!(
            "let ground = {frame}.blocks + {ground}u;\n    return open_in(ground, {frame}.hull,"
        ),
    ] {
        assert!(shader.contains(&said), "contact.wesl lacks {said}");
    }
}

/// Whether the table's cell of the ground at `place` names `slot`, found as the shader finds it.
fn names(table: &[Record], place: Vec2, slot: usize) -> bool {
    let cell = (place / CELL_M).floor().as_ivec2() & IVec2::splat(ACROSS as i32 - 1);
    let cell = cell.y as usize * ACROSS + cell.x as usize;
    table[cell / 2][cell % 2 * 2 + slot / 32] >> (slot % 32) & 1 == 1
}

/// GROUND A TANK DARKENS NAMES IT, turned and tilted, over the seam where the cells repeat and in every
/// slot, and ground well past it does not: the first is a hard edge across the shade, the second every
/// pixel of the map asking every tank. Mutants: a square touched by a corner alone left out, a wrap that
/// drops the sign, a slot past 31 written over another.
#[test]
fn the_cells_name_the_tanks_that_darken_their_ground() {
    let ground = Aabb3d::new(Vec3::new(0.1, -0.2, 0.4), Vec3::new(5.0, 1.8, 6.6)); // Fixture.
    let half = Vec3::from(ground.half_size());
    let past = half.length() + CELL_M * std::f32::consts::SQRT_2;
    for turn in 0..24 {
        let step = turn as f32;
        let hull = GlobalTransform::from(
            Transform::from_xyz(-262.0 + step, 30.0, 255.0 - step * 23.0).with_rotation(
                Quat::from_euler(EulerRot::YXZ, step * 0.7, step * 0.02, -0.3),
            ),
        );
        let named: Vec<usize> = cells_under(&hull, &ground).collect();
        for slot in [1, 31, 32, SLOTS - 1] {
            let mut table = vec![Record::default(); TANKS_AT];
            mark(&mut table, slot, named.iter().copied());
            let stands =
                |share: Vec3| hull.transform_point(Vec3::from(ground.center()) + half * share);
            for (x, z) in (-10..=10).flat_map(|x| (-10..=10).map(move |z| (x, z))) {
                let share = Vec3::new(x as f32, 0.0, z as f32) / 10.0;
                for height in [-1.0, 1.0] {
                    let place = stands(share.with_y(height)).xz();
                    assert!(names(&table, place, slot), "slot {slot}, {place}");
                }
            }
            for way in 0..16 {
                let way = Vec2::from_angle(way as f32 * std::f32::consts::TAU / 16.0);
                let place = stands(Vec3::ZERO).xz() + way * past;
                assert!(!names(&table, place, slot), "slot {slot}, {place}");
            }
        }
    }
}

/// THE SHADE IS WHERE THE FRAME DRAWS THE TANK, its turret's with its turret, and a tank that is not
/// drawn leaves none on the ground: else the shade trails every tank that drives, or gives away one the
/// player cannot see. A tank of no match, the Garage's or the x-ray's, stands on no battlefield. Its own
/// record stays all the while, for the floor under the Garage's armour asks it. Mutants: the table
/// written before the poses settle; the cells written for all.
#[test]
fn a_drawn_tank_darkens_the_ground_this_frame_stands_it_on() {
    let mut app = headless_shell();
    app.insert_resource(Looks::unmade())
        .init_resource::<Slots>()
        .add_plugins(plugin);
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
    let read = |app: &App| -> Vec<Record> {
        let buffers = app.world().resource::<Assets<ShaderBuffer>>();
        let table = (buffers.get(&TABLE)).and_then(ShaderBuffer::cast_slice);
        table.expect("the table is laid").to_vec()
    };
    let table = read(&app);
    assert!(names(&table, stands.translation.xz(), slot));
    assert!(!names(&table, away.translation.xz(), other_slot));
    // A point of each frame, found again from where the world has it.
    let at = Vec3::new(1.0, 0.5, -2.0);
    let found = |table: &[Record], first: usize, place: Vec3| {
        let rows = &table[TANKS_AT + slot * TANK_RECORDS + first..][..3];
        Vec3::from_slice(
            &(rows.iter())
                .map(|row| Vec4::from_array(row.map(f32::from_bits)).dot(place.extend(1.0)))
                .collect::<Vec<_>>(),
        )
    };
    let hull = found(&table, 0, stands.transform_point(at));
    assert!(hull.distance(at) < 1e-3, "the hull's frame: {hull}");
    // Its dirt and its belts lie where the shader looks for them.
    let own = &table[TANKS_AT + slot * TANK_RECORDS..][..TANK_RECORDS];
    assert!(dirt.wet() > 0.0, "fixture: mud, half of it wet");
    assert_eq!(own[6][2], dirt.wet().to_bits());
    assert_eq!(own[7..GEAR_AT], dirt.lies().map(record));
    assert_eq!(own[GEAR_AT..], tank_dirt::gear(kind).map(record));
    let on_turret = found(&table, 3, (stands * turned).transform_point(at));
    assert!(on_turret.distance(at) < 1e-3, "the turret's: {on_turret}");

    app.world_mut().entity_mut(tank).insert(Visibility::Hidden);
    app.update();
    let hidden = read(&app);
    assert!(!names(&hidden, stands.translation.xz(), slot));
    assert_eq!(hidden[TANKS_AT..], table[TANKS_AT..]);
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
