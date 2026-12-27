use bevy::ecs::system::RunSystemOnce;

use super::*;
use crate::headless_test::{finish_plugins, headless_shell};
use crate::track::link_view::TrackShoes;

/// Fixture: a map's side, m.
const WORLD_M: f32 = 1000.0;

/// The shipped law on a table of the test's own: the compute entry `check` writes the ground's share
/// at each query, a place and a normal.
fn law_module() -> String {
    let shader = include_str!("../../assets/shaders/contact.wesl");
    let law = &shader[shader
        .find("// THE GROUND'S SHARE.")
        .expect("the law's heading")..];
    format!(
        "@group(0) @binding(0) var<storage, read> contact_table: array<vec4<u32>>;
@group(0) @binding(1) var<storage, read> queries: array<array<vec4<f32>, 2>>;
@group(0) @binding(2) var<storage, read_write> shares: array<f32>;
{law}
@compute @workgroup_size(64)
fn check(@builtin(global_invocation_id) id: vec3<u32>) {{
    if id.x < arrayLength(&queries) {{
        shares[id.x] = ground_share(queries[id.x][0].xyz, queries[id.x][1].xyz);
    }}
}}
"
    )
}

/// The law the ground's pipeline compiles is valid WGSL and strides over the records this module
/// writes, so a broken edit fails here and not when a player's first ground is drawn.
#[test]
fn the_law_validates_and_reads_the_records_written() {
    let source = law_module();
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|err| panic!("{}", err.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .expect("the law validates");
    assert!(source.contains(&format!("const TANK_RECORDS = {TANK_RECORDS}u;")));
}

/// The box frame the table holds for `tank`.
fn box_from_world(grid: &Grid, table: &[Record], tank: usize) -> Mat4 {
    let words = (grid.across * grid.across).div_ceil(4) as usize;
    let block = words + BLOCK_TANKS * TANK_RECORDS;
    let at = 1 + tank / BLOCK_TANKS * block + words + tank % BLOCK_TANKS * TANK_RECORDS;
    let [x, y, z] = [0, 1, 2].map(|row| Vec4::from_array(table[at + row].map(f32::from_bits)));
    Mat4::from_cols(x, y, z, Vec4::W).transpose()
}

/// Whether the cell of the ground at `place` names `tank`.
fn names(grid: &Grid, table: &[Record], place: Vec2, tank: usize) -> bool {
    let across = grid.across as usize;
    let cell_m = WORLD_M / across as f32;
    let [x, z] = (place + WORLD_M / 2.0)
        .to_array()
        .map(|along| ((along / cell_m) as usize).min(across - 1));
    let cell = z * across + x;
    let block = (across * across).div_ceil(4) + BLOCK_TANKS * TANK_RECORDS;
    let word = table[1 + tank / BLOCK_TANKS * block + cell / 4][cell % 4];
    (word >> (tank % BLOCK_TANKS)) & 1 == 1
}

/// GROUND A TANK DARKENS NAMES IT, and ground well past its reach does not, however many tanks
/// stand: the first is a hard edge across the shade, the second every pixel of the map working out
/// every tank. Mutants: a cell left out at a border, a tank past the first block's 32 written over
/// another.
#[test]
fn a_cell_names_the_tanks_that_darken_it() {
    let grid = Grid::over(WORLD_M);
    let hull = HullBox::of(crate::kind::fixture());
    // Fixture: more tanks than a block holds, across the map and over its corners, off its cells.
    let tanks: Vec<_> = (0..40)
        .map(|tank| {
            let at = -500.0 + tank as f32 * 25.6;
            let pose = Transform::from_xyz(at, 30.0, at * if tank % 2 == 0 { 1.0 } else { -0.7 });
            (GlobalTransform::from(pose), hull)
        })
        .collect();
    let table = grid.table(&tanks);
    let past = (hull.reach + CELL_M) * std::f32::consts::SQRT_2;
    for (tank, (pose, _)) in tanks.iter().enumerate() {
        let centre = pose.transform_point(hull.centre);
        let found = box_from_world(&grid, &table, tank).transform_point3(centre);
        assert!(found.length() < 1e-3, "tank {tank}'s own row: {found}");
        for turn in 0..32 {
            let way = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 32.0);
            for (metres, named) in [(0.0, true), (0.99 * hull.reach, true), (past, false)] {
                let place = centre.xz() + way * metres;
                if place.abs().max_element() < WORLD_M / 2.0 {
                    assert_eq!(
                        names(&grid, &table, place, tank),
                        named,
                        "tank {tank}, {metres} m from it at {place}"
                    );
                }
            }
        }
    }
}

/// THE BOX STANDS CLEAR OF THE GROUND AND ENDS AT THE DECK. The first is what lets light in under a
/// tank: a box that counts a wheel or a belt lies on the ground and blackens it. The second keeps a
/// thrown turret's height out of the hull's shade. Held for every shipped kind.
#[test]
fn a_hulls_box_hangs_between_its_ground_and_its_turret() {
    for kind in crate::kind::shipped_kinds() {
        let hull = HullBox::of(kind);
        let ground = (kind.body().collision_points(Quat::IDENTITY))
            .map(|point| point.y)
            .fold(f32::INFINITY, f32::min);
        let clearance = hull.centre.y - hull.half_size.y - ground;
        // Absurd ends for a tank: a belly that scrapes a pebble, one a crouching person walks under.
        assert!(
            (0.1..1.0).contains(&clearance),
            "{}: its belly hangs {clearance} m over the ground",
            kind.id()
        );
        let deck = hull.centre.y + hull.half_size.y;
        assert!(
            deck < kind.body().height(),
            "{}: its hull reaches {deck} m, its turret's roof",
            kind.id()
        );
    }
}

/// THE SHADE IS WHERE THE FRAME DRAWS THE TANK: its row follows a pose written this frame, and a
/// tank that is not drawn leaves none. Mutant: the table written before the poses settle, whose
/// shade trails every tank that drives.
#[test]
fn a_drawn_tank_darkens_the_ground_this_frame_stands_it_on() {
    let mut app = headless_shell();
    app.add_plugins(plugin);
    finish_plugins(&mut app);
    let world = app.world_mut();
    world
        .run_system_once(
            |mut commands: Commands, mut buffers: ResMut<Assets<ShaderBuffer>>| {
                install(&mut commands, &mut buffers, WORLD_M);
            },
        )
        .expect("the render plugin's stores are there");
    let look = Look::fixture(
        Handle::default(),
        TrackShoes::fixture(Vec::new(), Handle::default()),
    );
    let centre = look.hull().centre;
    let tank = world
        .spawn((
            look,
            TankViewReady,
            Transform::default(),
            Visibility::Inherited,
        ))
        .id();
    app.update();

    let pose = Transform::from_xyz(120.0, 7.0, -40.0).with_rotation(Quat::from_rotation_y(0.7));
    app.world_mut().entity_mut(tank).insert(pose);
    app.update();
    let read = |app: &App| {
        let shade = app.world().resource::<ContactShade>();
        let buffers = app.world().resource::<Assets<ShaderBuffer>>();
        let table = (buffers.get(&shade.table)).and_then(|table| table.cast_slice::<Record>());
        let table = table.expect("the table stands");
        (
            names(&shade.grid, table, pose.translation.xz(), 0),
            box_from_world(&shade.grid, table, 0),
        )
    };
    let (named, frame) = read(&app);
    assert!(named, "the ground under the tank does not know it");
    let found = frame.transform_point3(pose.transform_point(centre));
    assert!(found.length() < 1e-3, "its box is {found} off");

    app.world_mut().entity_mut(tank).insert(Visibility::Hidden);
    app.update();
    assert!(!read(&app).0, "a hidden tank still darkens the ground");
}

/// The share of an even sky's light that `shape`, posed by `hull`, takes from a surface at `place`
/// facing `normal`: directions counted one by one, spread as the surface weighs them.
fn counted(hull: &GlobalTransform, shape: &HullBox, place: Vec3, normal: Vec3) -> f32 {
    const DIRECTIONS: u32 = 40_000;
    let box_from_world = hull.affine().inverse();
    let eye = box_from_world.transform_point3(place) - shape.centre;
    let (side, ahead) = normal.any_orthonormal_pair();
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    let blocked = (0..DIRECTIONS).filter(|&k| {
        let out = (k as f32 + 0.5) / DIRECTIONS as f32;
        let round = Vec2::from_angle(k as f32 * golden % std::f32::consts::TAU) * out.sqrt();
        let ray = side * round.x + ahead * round.y + normal * (1.0 - out).sqrt();
        let ray = box_from_world.transform_vector3(ray);
        let (one, other) = (
            (-shape.half_size - eye) / ray,
            (shape.half_size - eye) / ray,
        );
        let enters = one.min(other).max_element().max(0.0);
        enters <= one.max(other).min_element()
    });
    blocked.count() as f32 / DIRECTIONS as f32
}

/// Run the shipped law over `table`, one share per query.
fn run_law(table: &[Record], queries: &[[Vec4; 2]]) -> Vec<f32> {
    use bevy::tasks::block_on;
    use wgpu::util::DeviceExt;

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .expect("a headless compute adapter");
    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        .expect("a headless compute device");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("the ground's share"),
        source: wgpu::ShaderSource::Wgsl(law_module().into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("check"),
        compilation_options: default(),
        cache: None,
    });
    let input = |contents: &[u8]| {
        device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents,
            usage: wgpu::BufferUsages::STORAGE,
        })
    };
    let words = table.iter().flatten().copied();
    let table: Vec<u8> = words.flat_map(u32::to_le_bytes).collect();
    let lanes = queries.iter().flatten().flat_map(|lane| lane.to_array());
    let asked: Vec<u8> = lanes.flat_map(f32::to_le_bytes).collect();
    let size = 4 * queries.len() as u64;
    let output = |usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let shares = output(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let readback = output(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
    let buffers = [&input(&table), &input(&asked), &shares];
    let entries = [0, 1, 2].map(|binding| wgpu::BindGroupEntry {
        binding: binding as u32,
        resource: buffers[binding].as_entire_binding(),
    });
    let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut encoder = device.create_command_encoder(&default());
    {
        let mut pass = encoder.begin_compute_pass(&default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups((queries.len() as u32).div_ceil(64), 1, 1);
    }
    encoder.copy_buffer_to_buffer(&shares, 0, &readback, 0, size);
    queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    readback.map_async(wgpu::MapMode::Read, .., move |result| {
        send.send(result).expect("readback receiver");
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(30)),
        })
        .expect("headless compute completes");
    receive.recv().unwrap().expect("readback maps");
    let bytes = readback
        .get_mapped_range(..)
        .expect("the completed readback is mapped");
    (bytes.as_chunks::<4>().0.iter())
        .map(|&share| f32::from_le_bytes(share))
        .collect()
}

/// THE LAW IS EXACT: the shipped shader, over the shipped table, leaves the ground the share of the
/// sky that counting directions one by one leaves it: under the belly, at the belts, beside and
/// past them, on level ground and on slopes, with the tank level, tilted, in the air and down on
/// its belly. The owner judges the shade's strength by eye, which means nothing if the law is off.
/// The last tank is past the table's first block.
#[test]
#[ignore = "manual headless GPU correctness check; requires a compute adapter, never a window"]
fn the_ground_keeps_the_share_of_the_sky_a_count_of_directions_leaves_it() {
    let shape = HullBox::of(crate::kind::fixture());
    let tilt = |yaw, pitch, roll| Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
    // Fixture: the last tank stands alone, far enough from the rest that they hide nothing there.
    let mut tanks: Vec<_> = (0..BLOCK_TANKS)
        .map(|tank| Transform::from_xyz(-400.0 + tank as f32, 0.0, -400.0))
        .map(|pose| (GlobalTransform::from(pose), shape))
        .collect();
    let grid = Grid::over(WORLD_M);
    let mut worst = 0.0_f32;
    for (lift, turn) in [
        (0.0, Quat::IDENTITY),
        (0.0, tilt(0.7, 0.35, -0.2)),
        (1.5, tilt(2.0, 0.0, 0.3)),
        (-0.5, Quat::IDENTITY),
    ] {
        let pose = Transform::from_xyz(200.0, lift, 100.0).with_rotation(turn);
        tanks.truncate(BLOCK_TANKS);
        tanks.push((GlobalTransform::from(pose), shape));
        let mut queries = Vec::new();
        for along in [0.0, 0.6, 1.02, 1.4, 2.5] {
            for across in [0.0, 0.7, 1.02, 1.5, 4.0] {
                let level = Vec3::new(across * shape.half_size.x, 0.0, along * shape.half_size.z);
                for normal in [
                    Vec3::Y,
                    Vec3::new(0.5, 1.0, 0.2),
                    Vec3::new(-0.6, 1.0, -0.3),
                ] {
                    let place = Vec3::new(200.0, 0.0, 100.0) + level;
                    queries.push([place.extend(0.0), normal.normalize().extend(0.0)]);
                }
            }
        }
        let shares = run_law(&grid.table(&tanks), &queries);
        for ([place, normal], share) in queries.iter().zip(shares) {
            let (place, normal) = (place.truncate(), normal.truncate());
            let left = 1.0 - counted(&tanks[BLOCK_TANKS].0, &shape, place, normal);
            worst = worst.max((share - left).abs());
            // The count's own grain, and the shade left out past the reach.
            assert!(
                (share - left).abs() < 0.005,
                "lifted {lift} m, at {place} facing {normal}: {share}, counted {left}"
            );
        }
    }
    println!("the law is within {worst} of the count");
}
