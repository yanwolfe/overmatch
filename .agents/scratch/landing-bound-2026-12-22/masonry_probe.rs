// DOES MASONRY LAND DIFFERENTLY? A measurement, not a test, of the game's building-destruction
// model (game state only); nothing here is compiled by the crate, and it has not been run.
//
// It uses only what main and the landing-bound lane share, so the same file runs on both. In a
// bay, on each commit in turn (690abb3e2, then the lane's head):
//
//   echo 'include!("../../../.agents/scratch/landing-bound-2026-12-22/masonry_probe.rs");' \
//       >> src/construction/breakage/tests.rs
//   scripts/serial-cargo test --lib --features dev_ui,bitprobe masonry_probe -- \
//       --ignored --nocapture > tmp/masonry-<commit>.txt
//   git restore src/construction/breakage/tests.rs
//
// 690abb3e2 does not hold this file: copy it into that checkout's bay first. Compare the
// `masonry` lines of the two outputs by row. One start's count is no result: read each row's three
// starts together, and call a row moved only where the two commits' ranges do not overlap.

/// Per shipped construction, its ungrained element of most chunks clear of the ground, dropped from
/// 1, 2 and 3 m flat, on an edge and on a corner, from three starts a milliradian apart, and run
/// 3 s through the real solver. One line a drop: fragments, cracked bonds and parted joints.
#[test]
#[ignore = "a measurement, run by hand on two commits"]
fn masonry_probe() {
    let library = crate::construction::tests::shipped_library();
    let mut ids: Vec<String> =
        std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/constructions"))
            .expect("the shipped constructions folder")
            .map(|entry| entry.expect("a readable entry").file_name())
            .map(|name| name.into_string().expect("a plain id"))
            .collect();
    ids.sort_unstable();
    for id in ids {
        let Some(kind) = library.get(&id) else {
            println!("masonry {id}: no construction file, skipped");
            continue;
        };
        let group = (0..kind.layout.elements.len())
            .map(|e| {
                (kind.layout.chunks_of(e))
                    .filter(|&c| {
                        kind.structure.footing(c) == fracture::Footing::Clear
                            && kind.structure.chunks[c].material.grained().is_none()
                    })
                    .collect::<Vec<_>>()
            })
            .max_by_key(Vec::len)
            .filter(|group| group.len() > 1);
        let Some(group) = group.map(ChunkGroup::new) else {
            println!("masonry {id}: no masonry of two chunks, skipped");
            continue;
        };
        for drop_m in [1.0_f32, 2.0, 3.0] {
            for (pose, turn) in [
                ("flat", Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
                ("edge", Quat::from_rotation_z(0.5)),
                (
                    "corner",
                    Quat::from_rotation_z(0.5) * Quat::from_rotation_x(0.5),
                ),
            ] {
                for start in 0..3 {
                    let nudged = Quat::from_rotation_z(1e-3 * start as f32) * turn;
                    let [fragments, cracked, parted] =
                        masonry_landing(kind, &group, nudged, drop_m);
                    println!(
                        "masonry {id} chunks {} drop {drop_m} {pose} start {start}: \
                         fragments {fragments} cracked {cracked} parted {parted}",
                        group.len()
                    );
                }
            }
        }
    }
}

/// `group` of `kind`, freed and turned by `rotation`, its lowest point `drop_m` over flat ground
/// 60 m from the construction it left, 3 s later: its fragments, and the joints inside it that
/// cracked and that parted.
fn masonry_landing(
    kind: &Arc<ConstructionKind>,
    group: &ChunkGroup,
    rotation: Quat,
    drop_m: f32,
) -> [usize; 3] {
    let (mut app, construction) = composed_kind(false, kind);
    crate::debris::crumble::sim_plugin(&mut app);
    app.insert_resource(Gravity(Vec3::NEG_Y * crate::physical_laws::gravity_mps2()));
    {
        let mut placed = app.world_mut().get_mut::<Breakage>(construction).unwrap();
        for &c in group {
            placed.live.state.fate[c] = Fate::Fallen;
            placed.live.swapped[usize::from(kind.layout.element_of[c])] = true;
        }
    }
    let low = (group.iter())
        .flat_map(|&c| kind.layout.blocks[c].points.iter())
        .map(|p| (rotation * *p).y)
        .fold(f32::INFINITY, f32::min);
    let root = Transform::from_xyz(60.0, drop_m - low, 0.0).with_rotation(rotation);
    let live = Live::new(kind).freed(group);
    let launch = launch(kind, &live, group, &[]);
    let world = app.world_mut();
    world.spawn((
        RigidBody::Static,
        Position(Vec3::new(60.0, -0.5, 0.0)),
        Collider::cuboid(60.0, 1.0, 60.0),
        CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
    ));
    let mut queue = bevy::ecs::world::CommandQueue::default();
    spawn_group(
        &mut Commands::new(&mut queue, world),
        Departure {
            kind: kind.clone(),
            group: group.clone(),
            root,
            live,
            tick: 0,
            construction: 3,
            launch,
        },
    );
    queue.apply(world);
    for _ in 0..crate::sim_tick::seconds(3) {
        app.update();
    }
    let world = app.world_mut();
    let bodies: Vec<(Vec<usize>, Vec<bool>)> = (world.query::<(&Piece, &Breakage)>().iter(world))
        .filter(|(piece, _)| group.binary_search(&usize::from(piece.chunks[0])).is_ok())
        .map(|(piece, breakage)| {
            (
                piece.chunks.iter().map(|&c| usize::from(c)).collect(),
                breakage.live.state.cracked.clone(),
            )
        })
        .collect();
    let body_of = |c: usize| bodies.iter().position(|(chunks, _)| chunks.contains(&c));
    let inside: Vec<(usize, usize, usize)> = (kind.structure.joints.iter().enumerate())
        .filter_map(|(j, joint)| match joint.b {
            Side::Chunk(b) => (group.binary_search(&joint.a).is_ok()
                && group.binary_search(&b).is_ok())
            .then_some((j, joint.a, b)),
            Side::Ground => None,
        })
        .collect();
    let cracked = (inside.iter())
        .filter(|&&(j, ..)| bodies.iter().any(|(_, cracked)| cracked[j]))
        .count();
    let parted = (inside.iter())
        .filter(|&&(_, a, b)| body_of(a) != body_of(b))
        .count();
    [bodies.len(), cracked, parted]
}
