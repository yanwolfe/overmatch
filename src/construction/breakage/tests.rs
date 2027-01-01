//! The breakage invariants, about the game's environment destruction (game state only), on the
//! shipped construction and minimal generic fixtures: which chunk a test reads is chosen by a class rule (a breakable
//! element's chunk nearest its centre, a chunk with no anchor), never by its number.

use std::time::Duration;

use avian3d::prelude::*;
use bevy::time::TimeUpdateStrategy;

use super::*;
use crate::ballistics::MarchProbe;
use crate::construction::fracture::{Bond, FIT_ONLY_PRODUCTS};
use crate::construction::tests::{column_construction, shipped_house, shipped_kinds};
use crate::contact_transfer::ContactTransfers;
use crate::fill::Level;
use crate::scatter::MapInstance;

/// A fixture physics step, s: the simulation owner's tick (fixture data).
const STEP: f32 = crate::sim_tick::SIM_STEP.dt();

/// A placed owner's laws on `loads` and `holes` in a tick no answer enters.
fn placed_laws(
    kind: &ConstructionKind,
    live: &mut Live,
    loads: &[Load],
    holes: Vec<(usize, Hole)>,
) -> Changes {
    let judge = Judge::Answer {
        gone: None,
        changed: false,
    };
    run_laws(&kind.layout.element_of, live, judge, loads, holes)
}

/// Whether chunk `c` is a side of `joint`.
fn joins(joint: &Joint, c: usize) -> bool {
    joint.a == c || joint.b == Side::Chunk(c)
}

/// Placed construction `root`'s askings.
fn asking(app: &App, root: Entity) -> &Asking {
    match &app.world().get::<Breakage>(root).unwrap().hold {
        Hold::Placed(placed) => &placed.asking,
        Hold::Moving(_) => panic!("a placed construction"),
    }
}

/// Fixture: `kind` with every joint a bond of `seam`, by the fixing it had, and every substance's
/// own seam `seam`.
pub(crate) fn seamed(kind: &ConstructionKind, seam: fracture::Seam) -> Arc<ConstructionKind> {
    let mut kind = kind.clone();
    for joint in &mut kind.layout.joints {
        joint.bond = fracture::Bond::Bonded(fracture::Seam {
            fixing: joint.seam().and_then(|s| s.fixing),
            ..seam
        });
    }
    for material in &mut kind.layout.materials {
        material.seam = seam;
    }
    relaid(kind)
}

/// `kind` with what the laws read of its layout built anew.
fn relaid(kind: ConstructionKind) -> Arc<ConstructionKind> {
    let law = ConstructionKind::law_state(&kind.layout, &kind.asset).unwrap();
    Arc::new(ConstructionKind {
        structure: law.structure,
        parts: law.parts,
        equilibrium: law.equilibrium,
        carry: default(),
        ..kind
    })
}

/// The breakage sim on the offline physics with the solver's contact reading, the march probe,
/// and the shipped house spawned at the origin (unit scale), one fixed tick per update. `replica`
/// adds the replica marker.
fn composed(replica: bool) -> (App, Entity) {
    composed_kind(replica, &shipped_house())
}

pub(crate) fn composed_kind(replica: bool, kind: &Arc<ConstructionKind>) -> (App, Entity) {
    composed_at(replica, kind, Isometry3d::IDENTITY, Site::Level)
}

/// [`composed_kind`] with the construction at `pose` on `site`.
fn composed_at(
    replica: bool,
    kind: &Arc<ConstructionKind>,
    pose: Isometry3d,
    site: Site,
) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        bevy::transform::TransformPlugin,
        AssetPlugin::default(),
        crate::offline_physics(),
        sim_plugin,
        crate::debris::sim_plugin,
        crate::contact_transfer::sim_plugin,
        crate::ballistics::mount_march_probe,
    ))
    .init_asset::<Mesh>()
    .init_resource::<crate::ShotClock>()
    .insert_resource(Gravity::ZERO)
    .insert_resource(TimeUpdateStrategy::ManualDuration(
        crate::sim_tick::SIM_STEP.timestep,
    ));
    if replica {
        app.init_resource::<ClientReplica>();
    }
    while app.plugins_state() == bevy::app::PluginsState::Adding {
        std::thread::sleep(Duration::from_millis(1));
    }
    app.finish();
    app.cleanup();
    let world = app.world_mut();
    let mut queue = bevy::ecs::world::CommandQueue::default();
    let mut commands = Commands::new(&mut queue, world);
    let root = crate::construction::spawn(
        &mut commands,
        kind,
        MapInstance {
            id: "house_0001".to_owned(),
            ordinal: 3,
        },
        pose,
        site,
    );
    queue.apply(world);
    (app, root)
}

/// The game's environment destruction model: authority, replicas and presentation rely on
/// complete spawn state and stable source addresses through every split. The production plugin
/// must strike, release and split a non-house construction without loading a view, retaining
/// existing wear and shared geometry. A deferred constructor or a split that renumbers or heals
/// the surviving chunk breaks this witness. Fixture loads remove supports without adding motion.
#[test]
fn a_construction_is_complete_at_spawn_and_keeps_its_state_through_splits() {
    let kind = column_construction();
    let (mut app, root) = composed_kind(false, &kind);
    let initial = app.world().get::<Breakage>(root).unwrap();
    let structure = initial.live.structure.clone();
    assert_eq!(
        initial.live.state.pool,
        structure
            .chunks
            .iter()
            .map(fracture::full_pool)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        initial.live.state.fate,
        vec![Fate::Standing; structure.chunks.len()]
    );
    assert_eq!(
        initial.live.state.cracked,
        vec![false; structure.joints.len()]
    );
    assert_eq!(initial.live.swapped, vec![false; kind.asset.elements.len()]);
    assert_eq!(
        initial.live.holes,
        vec![Vec::<Hole>::new(); structure.chunks.len()]
    );
    let construction = initial.construction;
    // Runtime ownership is the source ordinal, independent of a map-placement marker.
    app.world_mut().entity_mut(root).remove::<MapInstance>();
    app.update();
    app.update();
    let deposit = |app: &mut App, owner: Entity, chunk: usize, share: f32| {
        let breakage = app.world().get::<Breakage>(owner).unwrap();
        let matter = &breakage.live.structure.chunks[chunk];
        let frame = breakage.physics_frame((
            app.world().get::<Position>(owner).unwrap(),
            app.world().get::<Rotation>(owner).unwrap(),
        ));
        let at = frame.translation + frame.rotation * matter.centroid;
        let (from, to) = (
            at - frame.rotation * Vec3::X * 0.5,
            at + frame.rotation * Vec3::X * 0.5,
        );
        let energy = share * fracture::full_pool(matter) * matter.material.crush;
        let volume = app
            .world_mut()
            .query::<(Entity, &ChildOf, Option<&ChunkCollider>, &BallisticVolume)>()
            .iter(app.world())
            .find(|(_, parent, address, _)| {
                parent.parent() == owner
                    && address.is_none_or(|address| usize::from(address.0) == chunk)
            })
            .unwrap()
            .0;
        let shell = app.world_mut().spawn(PenetrationMarks::default()).id();
        app.world_mut().trigger(ShellMarched {
            shell,
            marks_from: 0,
            cones_from: 0,
            burst: None,
            lines: vec![DeliveredLine {
                contacts: vec![(from, to)],
                crossing: crate::ballistics::VolumeCrossing {
                    volume,
                    entry: from,
                    end: to,
                    chord: from.distance(to),
                    cost: 0.0,
                    energy,
                    perforated: true,
                },
                entrance_energy: 0.0,
                momentum: Vec3::ZERO,
                entrance_momentum: Vec3::ZERO,
            }],
        });
        app.update();
        app.update();
        app.world_mut().despawn(shell);
    };
    deposit(&mut app, root, 2, 0.01);
    let worn = app.world().get::<Breakage>(root).unwrap().live.state.pool[2];
    assert!(worn < fracture::full_pool(&structure.chunks[2]));
    let holes = app.world().get::<Breakage>(root).unwrap().live.holes[2].clone();
    assert!(
        !holes.is_empty(),
        "the delivered line records a visual channel"
    );
    deposit(&mut app, root, 0, 1.25);
    let (parent, piece) = app
        .world_mut()
        .query::<(Entity, &Piece)>()
        .single(app.world())
        .unwrap();
    assert_eq!(
        piece.chunks,
        vec![1, 2],
        "source addresses survive departure"
    );
    assert_eq!(piece.construction, construction);
    let parent_state = app.world().get::<Breakage>(parent).unwrap();
    assert!(Arc::ptr_eq(&parent_state.kind, &kind));
    assert!(Arc::ptr_eq(&parent_state.live.structure, &structure));
    assert_eq!(
        parent_state.live.state.pool[2], worn,
        "departure keeps wear"
    );
    assert_eq!(
        parent_state.live.holes[2], holes,
        "departure keeps the chunk's view state"
    );
    deposit(&mut app, parent, 1, 1.25);
    assert!(
        app.world().get_entity(parent).is_err(),
        "a split retires its parent"
    );
    let (child, piece) = app
        .world_mut()
        .query::<(Entity, &Piece)>()
        .single(app.world())
        .unwrap();
    assert_eq!(
        piece.chunks,
        vec![2],
        "splitting never compacts source addresses"
    );
    assert_eq!(piece.construction, construction);
    let child_state = app.world().get::<Breakage>(child).unwrap();
    assert_eq!(child_state.construction, construction);
    assert!(Arc::ptr_eq(&child_state.live.structure, &structure));
    assert_eq!(
        child_state.live.state.pool[2], worn,
        "splitting never heals wear"
    );
    assert_eq!(
        child_state.live.holes[2], holes,
        "splitting keeps the chunk's view state"
    );
    assert_eq!(
        child_state.live.state.fate,
        vec![Fate::Dust, Fate::Dust, Fate::Standing]
    );
    let height = app.world().get::<Position>(child).unwrap().y;
    app.insert_resource(Gravity(Vec3::NEG_Y * crate::physical_laws::gravity_mps2()));
    for _ in 0..8 {
        app.update();
    }
    assert!(
        app.world().get::<Position>(child).unwrap().y < height,
        "the owned group falls through production physics"
    );

    let record = app.world().resource::<Record>().clone();
    let (mut replica, replica_root) = composed_kind(true, &kind);
    let replica_geometry = replica
        .world()
        .get::<Breakage>(replica_root)
        .unwrap()
        .live
        .structure
        .clone();
    replica
        .world_mut()
        .entity_mut(replica_root)
        .remove::<MapInstance>();
    replica.insert_resource(record);
    replica.update();
    assert_eq!(
        replica
            .world()
            .get::<Breakage>(replica_root)
            .unwrap()
            .shape()
            .fate,
        vec![Fate::Dust, Fate::Dust, Fate::Fallen],
        "the replica keeps the source addresses of split records"
    );
    {
        let mut record = replica.world_mut().resource_mut::<Record>();
        record.entries.clear();
        record.generation += 1;
    }
    replica.update();
    let reset = replica.world().get::<Breakage>(replica_root).unwrap();
    assert_eq!(reset.shape(), Shape::intact(&kind.layout));
    assert!(
        Arc::ptr_eq(&reset.live.structure, &replica_geometry),
        "a new ledger reuses geometry"
    );
}

/// Fixture support loss: sever every bond joining `group` to other matter or the ground and
/// request a zero-work evaluation on its first chunk.
fn isolate(app: &mut App, root: Entity, group: &[usize]) {
    let mut body = app.world_mut().get_mut::<Breakage>(root).unwrap();
    let live = &mut body.live;
    for (index, joint) in live.structure.joints.iter().enumerate() {
        let inside = match joint.b {
            Side::Chunk(b) => group.contains(&b),
            Side::Ground => false,
        };
        if group.contains(&joint.a) != inside {
            live.state.cracked[index] = true;
            live.state.separated[index] = true;
        }
    }
    app.world_mut().resource_mut::<Queue>().0.push(RawDeposit {
        changed: vec![root],
        ..default()
    });
}

/// The game's environment destruction: on every shipped kind, each chunk bears by the grain its
/// element declares, laid along that element's axis, and a chunk of an element that declares
/// none bears alike every way. The joint law (`fracture::Material::young_toward`) and the seams
/// (`fracture::Grained`) read no other grain, so a layout that drops or crosses an
/// element's frame fails here.
#[test]
fn shipped_kinds_lay_each_chunks_grain_along_its_elements() {
    use crate::construction::fracture::Grain;
    use crate::construction::schema::SurfaceFrame;
    let mut grained = 0;
    for kind in shipped_kinds() {
        let asset = &kind.asset.id;
        for (c, material) in kind.layout.materials.iter().enumerate() {
            let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
            match (element.surface_frame, material.grain) {
                (SurfaceFrame::Upright, Grain::None) => {}
                (SurfaceFrame::Grain(axis), Grain::Laid { axis: laid, .. }) => {
                    grained += 1;
                    assert!(
                        laid.dot(Vec3::from_array(axis)) > 1.0 - 1e-6,
                        "{asset}: chunk {c} bears along {laid}, its element's grain {axis:?}"
                    );
                }
                (frame, grain) => panic!("{asset}: chunk {c} framed {frame:?} bears by {grain:?}"),
            }
        }
    }
    assert!(grained > 0, "a shipped kind holds grained matter");
}

/// Spawns prepared departures as the departure boundary does, through one command queue.
fn spawn_departures(app: &mut App, departures: Vec<PreparedDeparture>) {
    let mut queue = bevy::ecs::world::CommandQueue::default();
    let mut commands = Commands::new(&mut queue, app.world());
    for departure in departures {
        spawn_prepared(&mut commands, departure);
    }
    queue.apply(app.world_mut());
}

/// The game's environment destruction: matter that leaves a structure stays in the world as a
/// body unless a named law removes it (a crush, the play-area floor). The smallest above-ground
/// chunk of every shipped kind, and of a fixture far smaller than any, freed alone, is one
/// dynamic piece with centroid-local colliders, and the ledger writes no dust for it. The Driver
/// and presentation rely on this for all freed matter. Mutants: a size or mass floor on a
/// released fragment (it goes to dust and no piece owns it); a body's local colliders dropped.
#[test]
fn freed_matter_of_any_size_stays_a_body_with_centroid_local_colliders() {
    // Fixture: the unit column scaled to 2 cm cells.
    let mut kinds = vec![scaled_column(0.02)];
    kinds.extend(shipped_kinds().cloned());
    for kind in &kinds {
        let structure = &kind.structure;
        let Some(chunk) = (0..structure.chunks.len())
            .filter(|&c| !structure.buried(c))
            .min_by(|&a, &b| {
                structure.chunks[a]
                    .volume
                    .total_cmp(&structure.chunks[b].volume)
            })
        else {
            continue; // A valid construction can have no above-ground matter to release.
        };
        let group = vec![chunk];
        let (mut app, root) = composed_kind(false, kind);
        app.update();
        app.update();
        let mass: f32 = group.iter().map(|&c| structure.chunks[c].mass).sum();
        let at = group
            .iter()
            .map(|&c| structure.chunks[c].centroid * structure.chunks[c].mass)
            .sum::<Vec3>()
            / mass;
        isolate(&mut app, root, &group);
        app.update();
        let (owner, piece) = app
            .world_mut()
            .query::<(Entity, &Piece)>()
            .iter(app.world())
            .find(|(_, piece)| piece.chunks.contains(&(chunk as u16)))
            .expect("unsupported matter releases through the common plugin");
        assert_eq!(
            piece.construction,
            app.world().get::<Breakage>(root).unwrap().construction
        );
        assert_eq!(
            piece.chunks,
            group.iter().map(|&c| c as u16).collect::<Vec<_>>()
        );
        assert_eq!(
            app.world().get::<Position>(owner).unwrap().0,
            at,
            "a released group's dynamic frame starts at its occupied centre of mass"
        );
        assert_eq!(
            app.world().get::<RigidBody>(owner),
            Some(&RigidBody::Dynamic)
        );
        assert!(Arc::ptr_eq(
            &app.world().get::<Breakage>(owner).unwrap().kind,
            kind
        ));
        let contact: Vec<_> = app
            .world_mut()
            .query::<(Entity, &ChildOf, &CollisionLayers, &ChunkCollider)>()
            .iter(app.world())
            .filter(|(_, parent, layers, _)| {
                parent.parent() == owner && layers.filters != LayerMask::NONE
            })
            .map(|(entity, _, _, chunk)| (entity, usize::from(chunk.0)))
            .collect();
        assert_eq!(
            contact.len(),
            group.len(),
            "one contact hull per released chunk"
        );
        app.world_mut()
            .entity_mut(owner)
            .insert(LinearVelocity(Vec3::X)); // Fixture motion.
        let before = app.world().get::<Position>(owner).unwrap().0;
        for _ in 0..8 {
            app.update();
        } // Fixture observation window.
        let after = app.world().get::<Position>(owner).unwrap().0;
        // What stands beside the group may hold it (`bounded`): any motion moves its frames.
        assert_ne!(after, before, "the common dynamic owner moves");
        for (entity, chunk) in contact {
            let world = app.world();
            assert_eq!(world.get::<ColliderOf>(entity).unwrap().body, owner);
            assert_eq!(
                world.get::<Transform>(entity).unwrap().translation,
                kind.structure.chunks[chunk].centroid
                    - app.world().get::<Breakage>(owner).unwrap().origin,
                "a permanent chunk frame moves relative to the dynamic owner"
            );
            let bound = world.get::<ColliderAabb>(entity).unwrap();
            let at = world.get::<Position>(entity).unwrap().0;
            let rotation = world.get::<Rotation>(entity).unwrap().0;
            let expected = world
                .get::<Collider>(entity)
                .unwrap()
                .aabb(at, rotation, 0.0);
            // Resolution: the engine's collision margin may expand the broad-phase bounds;
            // containment, rather than equality, is the spatial query contract.
            assert!(
                bound.min.cmple(expected.min).all() && bound.max.cmpge(expected.max).all(),
                "the common collider's live bounds contain its posed hull"
            );
            assert!(
                world
                    .get::<CollisionLayers>(entity)
                    .unwrap()
                    .interacts_with(crate::track::contact::run_face::run_layers()),
                "the freed hull meets the belt's run face"
            );
            assert!(
                app.world()
                    .get::<Collider>(entity)
                    .unwrap()
                    .shape()
                    .as_convex_polyhedron()
                    .is_some(),
                "the freed contact hull is direct centroid-local convex geometry"
            );
        }
        assert_eq!(
            app.world().get::<Breakage>(root).unwrap().live.state.fate[chunk],
            Fate::Fallen
        );
        assert!(
            !(app.world().resource::<Record>().entries.iter())
                .any(|entry| entry.event == Event::Dust(chunk as u16)),
            "{}: the ledger writes no dust for freed matter",
            kind.asset.id
        );
    }
}

/// The fixture's choice by class: a breakable element with at least three chunks level ground
/// leaves clear, so a fixture may write their fates without parting a joint, and the three of them
/// whose centroids lie nearest the element's centre, nearest first.
fn fixture_chunks(kind: &ConstructionKind) -> (usize, [usize; 3]) {
    let layout = &kind.layout;
    let clear = |e: usize| -> Vec<usize> {
        (layout.chunks_of(e))
            .filter(|&c| kind.structure.footing(c) == fracture::Footing::Clear)
            .collect()
    };
    let (e, mut chunks) = (0..layout.elements.len())
        .map(|e| (e, clear(e)))
        .find(|(_, chunks)| chunks.len() >= 3)
        .expect("the house has a breakable element with three chunks clear of the ground");
    let centre = layout.element_blocks[e].center();
    let centroid =
        |c: usize| Vec3::from_array(kind.asset.chunks[layout.chunks[c] as usize].centroid);
    chunks.sort_by(|&a, &b| {
        centroid(a)
            .distance(centre)
            .total_cmp(&centroid(b).distance(centre))
    });
    (e, [chunks[0], chunks[1], chunks[2]])
}

/// Element `e`'s outward thickness axis ([`schema::Element::outward`]).
fn across(kind: &ConstructionKind, e: usize) -> Vec3 {
    let (lo, hi) = kind.bounds();
    kind.asset.elements[e].outward((lo + hi) / 2.0)
}

/// A probe ray through chunk `c` inward along its element's thickness axis ([`across`]), from
/// half a metre outside its outer face to `beyond` m past its inner face.
fn through(kind: &ConstructionKind, e: usize, c: usize, beyond: f32) -> (Vec3, Dir3, f32) {
    let w = -across(kind, e);
    let along = || (kind.layout.element_blocks[e].points.iter()).map(|p| p.dot(w));
    let near = along().fold(f32::INFINITY, f32::min);
    let far = along().fold(f32::NEG_INFINITY, f32::max);
    let centroid = Vec3::from_array(kind.asset.chunks[kind.layout.chunks[c] as usize].centroid);
    let start = centroid + w * (near - 0.5 - centroid.dot(w));
    (start, Dir3::new(w).unwrap(), far - near + 0.5 + beyond)
}

/// A CHUNK TURNED TO DUST OR FALLEN NEVER BLOCKS A SHOT AS THE INTACT ELEMENT: before the break a
/// round through two chunks of a whole element meets the element; once the laws swap the element,
/// turn one chunk to dust and drop the other, the march of the next tick finds no collider where
/// either stood, and a round through a third, standing chunk meets that chunk's own collider, not
/// the element. A swap that kept the element's collider, or a derive that left a gone chunk's
/// collider (or none for a standing one), or a refit left to the next physics step, fails here.
#[test]
fn a_chunk_gone_never_blocks_as_the_intact_element() {
    let (mut app, root) = composed(false);
    let kind = shipped_house();
    let (e, [dusted, fallen, standing]) = fixture_chunks(&kind);
    {
        let mut probe = app.world_mut().resource_mut::<MarchProbe>();
        // Fixture: a probe disc 88 mm across.
        probe.radius = 0.044;
        // Each ray stops its disc's radius short of the far face: past it, another element may
        // abut this one.
        let short = -probe.radius;
        probe.rays = [dusted, fallen, standing]
            .map(|c| through(&kind, e, c, short))
            .to_vec();
    }
    app.update();
    app.update();
    let element = app
        .world_mut()
        .query::<(Entity, &Element)>()
        .iter(app.world())
        .find(|(_, k)| usize::from(k.0) == e)
        .map(|(entity, _)| entity)
        .unwrap();
    assert_eq!(
        app.world().resource::<MarchProbe>().reached.last(),
        Some(&vec![Some(element); 3]),
        "whole, the element stops every ray"
    );
    {
        let mut breakage = app.world_mut().get_mut::<Breakage>(root).unwrap();
        let live = &mut breakage.live;
        live.swapped[e] = true;
        live.state.fate[dusted] = Fate::Dust;
        live.state.fate[fallen] = Fate::Fallen;
    }
    let ticks = app.world().resource::<MarchProbe>().reached.len();
    app.update();
    app.update();
    let world = app.world_mut();
    let chunk_of = world
        .query::<(Entity, &ChunkCollider)>()
        .iter(world)
        .find(|(_, c)| usize::from(c.0) == standing)
        .map(|(entity, _)| entity)
        .expect("the standing chunk is a collider");
    let reached = &world.resource::<MarchProbe>().reached;
    assert!(reached.len() > ticks);
    assert_eq!(
        reached.last(),
        Some(&vec![None, None, Some(chunk_of)]),
        "broken, the gone chunks block nothing and the standing one blocks as itself"
    );
    assert!(world.get_entity(element).is_err(), "the element is gone");
}

/// THE RECORD A REPLICA DERIVES FROM IS THE AUTHORITY'S STATE: the laws run on the authority's
/// copy of the house (a chunk above grade with no anchor whose every neighbour takes more than
/// its pool, so it is left with no joint and falls; the deposit's sources crack seams around),
/// and a replica
/// fed only the record's events derives the same swaps, fates and cracks, and stands exactly the
/// standing chunks of the swapped elements as colliders. A replaced record (another link's) stands
/// the house whole again with its elements. A replica that missed an event kind, or derived from
/// anything but the record, fails here.
#[test]
fn the_record_a_replica_derives_from_is_the_authoritys() {
    let kind = shipped_house();
    let mut authority = Live::new(&kind);
    let structure = authority.structure.clone();
    let anchored: Vec<bool> = (0..structure.chunks.len())
        .map(|c| {
            structure.buried(c)
                || structure
                    .joints
                    .iter()
                    .any(|j| j.a == c && j.b == Side::Ground)
        })
        .collect();
    let (_, [centre, ..]) = fixture_chunks(&kind);
    let lone = if anchored[centre] {
        (0..structure.chunks.len()).find(|&c| !anchored[c]).unwrap()
    } else {
        centre
    };
    let neighbours: Vec<usize> = structure
        .joints
        .iter()
        .filter_map(|j| match j.b {
            Side::Chunk(b) if j.a == lone => Some(b),
            Side::Chunk(b) if b == lone => Some(j.a),
            _ => None,
        })
        .collect();
    assert!(!neighbours.is_empty());
    let hits: Vec<(usize, Vec3, f32, Vec3)> = neighbours
        .iter()
        .map(|&c| {
            let chunk = &structure.chunks[c];
            let energy = 2.0 * fracture::full_pool(chunk) * chunk.material.crush;
            (c, chunk.centroid, energy, Vec3::ZERO)
        })
        .collect();
    let loads = Load::field(&hits, |c| structure.chunks[c].material.crush);
    let changes = placed_laws(&kind, &mut authority, &loads, Vec::new());
    for kind_of in [
        |e: &Event| matches!(e, Event::Dust(_)),
        |e: &Event| matches!(e, Event::Crack(_)),
    ] {
        assert!(changes.events.iter().any(kind_of), "{:?}", changes.events);
    }
    assert_eq!(authority.state.fate[lone], Fate::Fallen);

    let (mut app, root) = composed(true);
    app.world_mut()
        .resource_mut::<Record>()
        .entries
        .extend(changes.events.iter().map(|&event| Entry {
            construction: 3,
            event,
            tick: 7,
        }));
    app.update();
    let world = app.world_mut();
    let derived = world.get::<Breakage>(root).unwrap().shape();
    assert_eq!(
        derived,
        authority.shape(&kind.layout),
        "the replica's shape is the authority's"
    );
    let present: usize = (0..kind.layout.chunks.len())
        .filter(|&c| derived.chunk_present(&kind.layout, c))
        .count();
    assert_eq!(
        world.query::<&ChunkCollider>().iter(world).count(),
        present,
        "one collider per standing chunk of a swapped element"
    );
    let swapped = derived.swapped.iter().filter(|s| **s).count();
    assert_eq!(
        world.query::<&Element>().iter(world).count(),
        kind.asset.elements.len() - swapped
    );

    let mut record = world.resource_mut::<Record>();
    record.entries.clear();
    record.generation += 1;
    app.update();
    let world = app.world_mut();
    assert_eq!(
        world.get::<Breakage>(root).unwrap().shape(),
        Shape::intact(&kind.layout),
        "a replaced record stands the house whole"
    );
    assert_eq!(world.query::<&ChunkCollider>().iter(world).count(), 0);
    assert_eq!(
        world.query::<&Element>().iter(world).count(),
        kind.asset.elements.len()
    );
}

/// A ROUND MEETS A FALLEN PIECE AS ITS SUBSTANCE: a fallen group's body carries each chunk as a
/// collider on the layer the walk reads, a ballistic volume of its element's substance, so the
/// march of the next tick through the piece reaches its chunk. A piece spawned out of ballistics or
/// as no volume fails here.
#[test]
fn a_round_meets_a_fallen_piece_as_its_substance() {
    let (mut app, _) = composed(false);
    let kind = shipped_house();
    let (e, [c, ..]) = fixture_chunks(&kind);
    let live = Live::new(&kind);
    let lifted = Transform::from_xyz(30.0, 0.0, 0.0);
    {
        let world = app.world_mut();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        spawn_piece(
            &mut commands,
            &kind,
            (3, lifted),
            &[c],
            launch(&kind, &live, &[c], &[]),
        );
        queue.apply(world);
    }
    let (origin, dir, length) = through(&kind, e, c, 0.3);
    app.world_mut().resource_mut::<MarchProbe>().rays =
        vec![(origin + lifted.translation, dir, length)];
    app.world_mut().resource_mut::<MarchProbe>().radius = 0.044;
    app.update();
    app.update();
    let world = app.world();
    let hit = world
        .resource::<MarchProbe>()
        .reached
        .last()
        .and_then(|rays| rays[0])
        .expect("the probe meets the piece");
    let volume = world
        .get::<BallisticVolume>(hit)
        .expect("a ballistic volume");
    let element = &kind.asset.elements[e];
    assert_eq!(
        volume.substance,
        kind.asset.materials[usize::from(element.material)]
    );
    let body = world.get::<ChildOf>(hit).unwrap().parent();
    assert!(world.get::<Piece>(body).is_some());
}

/// The game's environment destruction: freed groups with stable support come to rest, asleep,
/// within Avian's configured rest window. The server's rubble lifecycle relies on it.
/// Fixture: a column loses its base and lands on a level triangulated bed; its flat footprint
/// supplies stable support. Disabling sleep on spawned groups must fail.
#[test]
fn settled_freed_matter_rests_within_avians_rest_window() {
    let kind = column_construction();
    let (mut app, root) = composed_kind(false, &kind);
    crate::debris::crumble::sim_plugin(&mut app);
    crate::headless_test::start_fixed_clock(&mut app);
    app.insert_resource(Gravity(Vec3::NEG_Y * crate::physical_laws::gravity_mps2()));
    // Fixture: a level triangulated bed and an off-origin, yawed column clear of its edges.
    let grid = crate::terrain_grid::HeightGrid::new(
        vec![0.0; 9].into(),
        3,
        crate::terrain_grid::TerrainExtent {
            world_size_m: 40.0,
            ..crate::terrain_grid::FIXTURE_EXTENT
        },
    );
    let bed = Vec3::new(512.0, 32.0, 128.0);
    let pose = Transform::from_translation(bed + Vec3::new(0.3, 0.0, 0.7))
        .with_rotation(Quat::from_rotation_y(0.3));
    app.world_mut().entity_mut(root).insert((
        pose,
        Position(pose.translation),
        Rotation(pose.rotation),
    ));
    app.world_mut().spawn((
        RigidBody::Static,
        Position(bed),
        crate::terrain_grid::heightfield_collider(&grid, crate::terrain_grid::FIXTURE_FLOOR_M),
        crate::ground_types::GroundTypes::load_shipped().terrain_friction(),
        CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
    ));
    app.update();
    app.update();
    let supports: BTreeSet<_> = kind.asset.anchors.iter().map(|a| a.chunk).collect();
    // Fixture: every support turned to dust in place, so the rest comes loose with no launch.
    let mut owner = app.world_mut().get_mut::<Breakage>(root).unwrap();
    for c in 0..kind.structure.chunks.len() {
        if kind.structure.buried(c) || supports.contains(&kind.layout.chunks[c]) {
            owner.live.state.fate[c] = Fate::Dust;
        }
    }
    app.world_mut().resource_mut::<Queue>().0.push(RawDeposit {
        changed: vec![root],
        ..default()
    });
    let dt = app
        .world()
        .resource::<Time<Fixed>>()
        .timestep()
        .as_secs_f32();
    let rest = app.world().resource::<TimeToSleep>().0;
    // DERIVED: one step exposes the contact solve and one commits island sleeping.
    let allowance = 2.0 * dt;
    let mut quiet = 0.0;
    // Fixture watchdog for the collapse transient, separate from the sleep eligibility deadline.
    for _ in 0..((30.0 + rest + allowance) / dt).ceil() as usize {
        app.update();
        let pieces: Vec<_> = app
            .world_mut()
            .query_filtered::<Entity, With<Piece>>()
            .iter(app.world())
            .collect();
        let resting = !pieces.is_empty() && pieces.iter().all(|&piece| rests(app.world(), piece));
        quiet = if resting { quiet + dt } else { 0.0 };
        if quiet >= rest + allowance {
            assert!(
                pieces
                    .iter()
                    .all(|&piece| app.world().get::<Sleeping>(piece).is_some()),
                "every piece rested for {quiet} s without a mover, exceeding Avian's {rest} s rest window"
            );
            for piece in pieces {
                let source = app.world().get::<Breakage>(piece).unwrap().origin;
                assert!(
                    app.world().get::<Position>(piece).unwrap().0.y
                        < pose.translation.y + (pose.rotation * source).y,
                    "freed matter must fall onto the bed before sleeping"
                );
            }
            return;
        }
    }
    panic!("Fixture did not sustain rest for Avian's {rest} s sleep window");
}

/// THE DEPOSITS' WORLD BALL NEVER DROPS WHAT THE CONSTRUCTION'S BOUNDS ACCEPT: for the shipped house
/// (fixture data) at a fixture pose, every blast direction whose ray from a fixture
/// point the bounds' own test meets ([`Block::span`] in the construction frame) passes
/// [`Frame::may_meet`], from points inside, beside, above and 1.4 km from the house; and every
/// fixture point the field-stop test admits passes [`Frame::may_hold`]. A ball that clipped the
/// bounds would drop a blast ray or a field stop the construction took, and with it a deposit; the
/// deposits rely on the ball only to skip work.
#[test]
fn the_world_ball_keeps_every_ray_the_bounds_meet() {
    let kind = shipped_house();
    let (lo, hi) = kind.bounds();
    let pose = Transform::from_xyz(312.5, -4.25, -187.0).with_rotation(Quat::from_rotation_y(0.7));
    let frame = Frame::new(&pose, (lo, hi));
    let bounds = Block::cuboid(lo, hi);
    let world = |p: Vec3| pose.translation + pose.rotation * p;
    let middle = (lo + hi) / 2.0;
    let origins = [
        world(middle),
        world(Vec3::new(hi.x + 0.3, middle.y, middle.z)),
        world(Vec3::new(middle.x, hi.y + 2.0, lo.z - 0.5)),
        world(hi + Vec3::splat(6.0)),
        world(middle) + Vec3::new(1400.0, 3.0, -50.0),
    ];
    let mut met = 0;
    for origin in origins {
        let local = frame.local(origin);
        for &(dir, _) in fracture::blast_directions() {
            if bounds.span(local, frame.turn(dir)).is_some() {
                met += 1;
                assert!(
                    frame.may_meet(origin, dir),
                    "{dir} from {origin} meets the bounds"
                );
            }
        }
    }
    assert!(
        met > fracture::BLAST_RAYS,
        "the fixture points meet the bounds"
    );
    let slack = Vec3::splat(STOP_TOLERANCE_M);
    for corner in 0..8 {
        let pick = |bit: usize, a: f32, b: f32| if corner >> bit & 1 == 0 { a } else { b };
        let local = Vec3::new(
            pick(0, lo.x - slack.x, hi.x + slack.x),
            pick(1, lo.y - slack.y, hi.y + slack.y),
            pick(2, lo.z - slack.z, hi.z + slack.z),
        );
        assert!(
            frame.may_hold(world(local), STOP_TOLERANCE_M),
            "corner {corner}"
        );
    }
}

/// A round's line through law chunk `c` (construction frame, unit scale): 10 cm along unit `w` about
/// the chunk's centroid, carrying `share` of its full pool.
fn line_through_chunk(
    structure: &Structure,
    w: Vec3,
    c: usize,
    share: f32,
) -> (usize, Vec3, Vec3, f32) {
    let chunk = &structure.chunks[c];
    (
        c,
        chunk.centroid - w * 0.05,
        chunk.centroid + w * 0.05,
        share * fracture::full_pool(chunk) * chunk.material.crush,
    )
}

/// Rounds' lines through `structure` as the laws read them with no blow ([`Load::line`]).
fn line_loads(structure: &Structure, lines: &[(usize, Vec3, Vec3, f32)]) -> Vec<Load> {
    lines
        .iter()
        .flat_map(|&(c, entry, end, energy)| {
            Load::line(
                c,
                &structure.chunks[c].material,
                entry,
                end,
                energy,
                Vec3::ZERO,
            )
        })
        .collect()
}

/// A fixture scab thrown off law chunk `c` at its centroid, taking `share` of its pool, and its
/// removal load ([`Load::blast`]'s): no cavity energy, impulse or peak force. ASSUMED fixture
/// volume, not a Law 2 reading.
fn scab_on(structure: &Structure, c: usize, share: f32) -> (Vec<Load>, Vec<fracture::Scab>) {
    let chunk = &structure.chunks[c];
    let crushed = share * fracture::full_pool(chunk);
    let removal = Load {
        chunk: c,
        at: chunk.centroid,
        energy: 0.0,
        blow: Vec3::ZERO,
        press: Vec3::ZERO,
        peak: None,
        origin: Origin::Field,
        crushed,
    };
    let scab = fracture::Scab {
        chunk: c,
        at: chunk.centroid,
        mass: crushed * chunk.material.density,
        velocity: Vec3::ZERO,
    };
    (vec![removal], vec![scab])
}

/// The record entries of `changes` on the composed house (ordinal 3) at `tick`.
fn entries(changes: &Changes, tick: u32) -> Vec<Entry> {
    changes
        .events
        .iter()
        .map(|&event| Entry {
            construction: 3,
            event,
            tick,
        })
        .collect()
}

/// The holes a replica's house holds.
fn held_holes(app: &App, root: Entity) -> Vec<Vec<Hole>> {
    app.world()
        .get::<Breakage>(root)
        .unwrap()
        .live
        .holes
        .clone()
}

/// A CHANNEL SAYS WHAT WAS CRUSHED TO MAKE IT, and a dish nothing: a wall is heard to be pierced as hard
/// as the round spent itself on it (`sfx::breaking`). Mutants: the ends past the faces counted in, a
/// scab priced as if it had been crushed.
#[test]
fn a_channel_says_what_was_crushed_to_make_it() {
    let kind = shipped_house();
    let (e, [c, ..]) = fixture_chunks(&kind);
    let live = Live::new(&kind);
    let chunk = &live.structure.chunks[c];
    let block = &kind.layout.blocks[c];
    let centroid = Vec3::from(kind.asset.chunks[kind.layout.chunks[c] as usize].centroid);
    let w = across(&kind, e);
    // From face to face: a hole is as deep as the chunk along it.
    let deep = |way: Vec3| {
        (block.planes.iter())
            .filter(|(n, _)| n.dot(way) > 0.0)
            .map(|(n, o)| (o - n.dot(centroid)) / n.dot(way))
            .fold(f32::INFINITY, f32::min)
    };
    let (from, to) = (centroid - w * deep(-w), centroid + w * deep(w));
    // Fixture: a hole narrower than it is deep, and one so wide that it is cut as a ball.
    for radius in [0.05, 2.0 * from.distance(to)] {
        let long = from.distance(to).max(4.0 / 3.0 * radius);
        let joules = std::f32::consts::PI * radius * radius * long * chunk.material.crush;
        let [(_, hole)] = holes_of(&kind, &[(c, from, to, joules)], &[])[..] else {
            panic!("one channel");
        };
        let (middle, m3) = hole.crushed(centroid, block).expect("a channel");
        let crushed_j = m3 * chunk.material.crush;
        // A hole is kept to the millimetre.
        assert!(
            (crushed_j / joules - 1.0).abs() < 0.03,
            "{crushed_j} of {joules} J"
        );
        assert!(middle.distance(from.midpoint(to)) < 0.003, "{middle}");
    }
    let (_, scabs) = scab_on(&live.structure, c, 0.05);
    let [(_, dish)] = holes_of(&kind, &[], &scabs)[..] else {
        panic!("one dish");
    };
    assert_eq!(dish.crushed(centroid, block), None);
}

/// THE CLIENTS HOLD THE AUTHORITY'S HOLES, A LATE JOINER TOO: two deposits on the authority's
/// house, a round's line through one chunk and a blast's ray on another, each cut a hole the laws
/// keep (a channel along the line, a dish about the stop); a replica fed the record as it grows and
/// a late joiner fed it whole hold every chunk's holes as the authority does, in order. The view
/// draws from a replica's lists, so a derive that dropped a hole event, put it in another chunk or
/// kept it twice fails here.
#[test]
fn the_clients_hold_the_authoritys_holes_a_late_joiner_too() {
    let kind = shipped_house();
    let (e, [channel_chunk, dish_chunk, _]) = fixture_chunks(&kind);
    let mut authority = Live::new(&kind);
    let lines = [line_through_chunk(
        &authority.structure,
        across(&kind, e),
        channel_chunk,
        0.05,
    )];
    let loads = line_loads(&authority.structure, &lines);
    let holes = holes_of(&kind, &lines, &[]);
    let first = placed_laws(&kind, &mut authority, &loads, holes);
    let (removal, scabs) = scab_on(&authority.structure, dish_chunk, 0.05);
    let holes = holes_of(&kind, &[], &scabs);
    let second = placed_laws(&kind, &mut authority, &removal, holes);
    let [channel] = authority.holes[channel_chunk][..] else {
        panic!("one channel: {:?}", authority.holes[channel_chunk]);
    };
    let [dish] = authority.holes[dish_chunk][..] else {
        panic!("one dish: {:?}", authority.holes[dish_chunk]);
    };
    assert_ne!(channel.from, channel.to, "a channel runs along its line");
    assert_eq!(dish.from, dish.to, "a dish is a ball about its stop");

    let (mut growing, root) = composed(true);
    for (changes, tick) in [(&first, 7), (&second, 9)] {
        growing
            .world_mut()
            .resource_mut::<Record>()
            .entries
            .extend(entries(changes, tick));
        growing.update();
    }
    let (mut late, late_root) = composed(true);
    late.world_mut().resource_mut::<Record>().entries =
        [entries(&first, 7), entries(&second, 9)].concat();
    late.update();
    assert_eq!(held_holes(&growing, root), authority.holes, "growing");
    assert_eq!(held_holes(&late, late_root), authority.holes, "late joiner");
}

/// A CRUSHED CHUNK IS GONE ALIKE FROM A CLIENT PRESENT AND ONE THAT JOINS LATER, AND ITS LAY IS IN THE
/// RECORD ALONE: a joiner receives no carrier for a chunk crushed before it came, and its peers
/// lose theirs. Mutants: the replica's shape without the crushed arm; the lay's turn or millimetres
/// written in another scale than they are read.
#[test]
fn the_clients_lose_a_crushed_chunk_alike_and_read_its_lay_from_the_record() {
    let kind = column_construction();
    // Fixture: a pose a map holds, far from the origin and turned about no axis of the frame.
    let (at, turn) = (
        Vec3::new(-731.258, 12.346, 1204.771),
        Quat::from_euler(EulerRot::YXZ, 2.1, -0.4, 0.9),
    );
    let log = [
        (Event::Separate(RecordJoint(1)), 6),
        (Event::Crushed(2, Lay::of(at, turn), Level::of(12.0)), 9),
    ]
    .map(|(event, tick)| Entry {
        construction: 3,
        event,
        tick,
    });
    let shape = |app: &App, root: Entity| {
        let owner = app.world().get::<Breakage>(root).unwrap();
        owner.live.shape(&kind.layout)
    };
    let (mut present, root) = composed_kind(true, &kind);
    for entry in log {
        (present.world_mut().resource_mut::<Record>().entries).push(entry);
        present.update();
    }
    let (mut joiner, late) = composed_kind(true, &kind);
    joiner.world_mut().resource_mut::<Record>().entries = log.to_vec();
    joiner.update();
    let held = shape(&present, root);
    assert_eq!(held.fate[2], Fate::Dust);
    assert_eq!(held, shape(&joiner, late));

    let Event::Crushed(_, lay, _) = log[1].event else {
        unreachable!("the fixture's second entry");
    };
    let pose = lay.pose().expect("a unit turn");
    // DERIVED: half a millimetre an axis, and f32 there; half of a 127th a component.
    assert!(pose.translation.distance(at) < 1.5e-3);
    assert!(pose.rotation.angle_between(turn) < 0.02);
}

/// A HOLE CHANGES NO COLLIDER, MASS OR STRUCTURAL RESULT: two copies of the house take the same
/// round twice (its line and its push, fixture data under the chunk's punch-ring energy, so the
/// chunk stands for the second), one cutting the line's hole and one not; the second round meets
/// the holed chunk whole. Their events but the holes, their loose groups, structural
/// failures, laws' state, swaps and chunk table are the same. A replica fed the record without its
/// holes, then the holes, keeps the very same colliders and shape. The owner's decision (a hole is
/// drawn only) rests on it: a hole read by a law, the mass or the colliders fails here.
#[test]
fn a_hole_changes_no_collider_mass_or_structural_result() {
    let kind = shipped_house();
    let (e, [c, ..]) = fixture_chunks(&kind);
    let mut cut = Live::new(&kind);
    let mut whole = Live::new(&kind);
    let line = line_through_chunk(&cut.structure, across(&kind, e), c, 0.3);
    let push = Load {
        chunk: c,
        at: cut.structure.chunks[c].centroid,
        energy: 0.0,
        crushed: 0.0,
        blow: (line.2 - line.1).normalize() * 10.0,
        press: Vec3::ZERO,
        peak: None,
        origin: Origin::Field,
    };
    let loads: Vec<Load> = line_loads(&cut.structure, &[line])
        .into_iter()
        .chain([push])
        .collect();
    let holes = holes_of(&kind, &[line], &[]);
    let mut record = Vec::new();
    for tick in [7, 9] {
        let with = placed_laws(&kind, &mut cut, &loads, holes.clone());
        let without = placed_laws(&kind, &mut whole, &loads, Vec::new());
        assert!(
            with.events.contains(&Event::Hole(c as u16, holes[0].1)),
            "round {tick} holes the chunk: {:?}",
            with.events
        );
        let kept: Vec<Event> = with
            .events
            .iter()
            .copied()
            .filter(|event| !matches!(event, Event::Hole(..)))
            .collect();
        assert_eq!(kept, without.events);
        assert_eq!(with.groups, without.groups);
        assert_eq!(with.asks, without.asks);
        record.extend(entries(&with, tick));
    }
    assert_eq!(cut.state, whole.state);
    assert_eq!(cut.swapped, whole.swapped);
    assert_eq!(cut.structure.chunks, whole.structure.chunks);

    let (mut app, root) = composed(true);
    let (holed, unholed): (Vec<Entry>, Vec<Entry>) = record
        .into_iter()
        .partition(|entry| matches!(entry.event, Event::Hole(..)));
    app.world_mut().resource_mut::<Record>().entries = unholed;
    app.update();
    let colliders = |app: &mut App| {
        let world = app.world_mut();
        let mut chunks: Vec<(Entity, u16)> = world
            .query::<(Entity, &ChunkCollider)>()
            .iter(world)
            .map(|(entity, chunk)| (entity, chunk.0))
            .collect();
        chunks.sort_unstable();
        let mut elements: Vec<Entity> = world
            .query_filtered::<Entity, With<Element>>()
            .iter(world)
            .collect();
        elements.sort_unstable();
        (
            chunks,
            elements,
            world.get::<Breakage>(root).unwrap().shape(),
        )
    };
    let before = colliders(&mut app);
    assert!(!before.0.is_empty(), "the round swapped the element");
    app.world_mut()
        .resource_mut::<Record>()
        .entries
        .extend(holed);
    app.update();
    assert_eq!(held_holes(&app, root)[c].len(), 2);
    assert_eq!(colliders(&mut app), before, "the holes moved no collider");
}

/// ONLY THE POOL DECIDES DUST, THE CAP ONLY BOUNDS WHAT IS DRAWN: lines far too weak to spend a
/// chunk's pool each keep a hole up to [`HOLES_PER_CHUNK`]; every later line still wears the pool,
/// records no hole and leaves the chunk standing, until the volume they crushed spends the pool.
/// The view's table and the shared record rely on the bound and the laws on the pool alone: a count
/// that dusts a chunk, or a wear dropped past the cap, fails this. ASSUMED fixture: one repeated
/// line sized so that four lines past the cap spend the pool, on seams too strong to open first.
#[test]
fn past_the_cap_a_chunk_stands_until_its_pool_is_spent() {
    let kind = shipped_house();
    let (e, [c, ..]) = fixture_chunks(&kind);
    let mut live = Live::new(&kind);
    let to_spend = HOLES_PER_CHUNK + 4;
    let line = line_through_chunk(&live.structure, across(&kind, e), c, 1.0 / to_spend as f32);
    let holes = holes_of(&kind, &[line], &[]);
    assert_eq!(holes.len(), 1);
    let loads = line_loads(&live.structure, &[line]);
    let mut strong = Structure::clone(&live.structure);
    for joint in strong.joints_mut() {
        if let Bond::Bonded(seam) = &mut joint.bond {
            *seam = fracture::Seam {
                fixing: seam.fixing,
                tensile: 1e12,
                bending: 1e12,
                fracture_energy: 1e12,
                shear: fracture::Shear {
                    cohesion: 1e12,
                    energy: 1e12,
                },
            };
        }
    }
    live.structure = Arc::new(fracture::bound::Built::new(strong));
    let spent_at = (1..=to_spend + 1)
        .find(|&k| {
            let pool = live.state.pool[c];
            let changes = placed_laws(&kind, &mut live, &loads, holes.clone());
            if changes.events.contains(&Event::Dust(c as u16)) {
                return true;
            }
            let holed = changes
                .events
                .iter()
                .any(|event| matches!(event, Event::Hole(h, _) if usize::from(*h) == c));
            assert!(live.state.pool[c] < pool, "line {k} wears the pool");
            assert_eq!(live.state.fate[c], Fate::Standing, "line {k}");
            assert_eq!(
                holed,
                k <= HOLES_PER_CHUNK,
                "line {k}: {:?}",
                changes.events
            );
            assert_eq!(live.holes[c].len(), k.min(HOLES_PER_CHUNK));
            false
        })
        .expect("the crushed volume spends the pool");
    assert!(
        spent_at.abs_diff(to_spend) <= 1,
        "the pool, not the count, emptied at line {spent_at} of {to_spend}"
    );
}

/// A hole's volume against the crushed volume it should hold, and the relative bound the
/// millimetre rounding allows.
#[derive(Debug)]
struct Volume {
    held: f32,
    crushed: f32,
    bound: f32,
}

impl Volume {
    fn check(&self) {
        let error = (self.held - self.crushed).abs() / self.crushed;
        assert!(error <= self.bound, "{self:?}: off by {error}");
    }
}

/// A HOLE HOLDS THE VOLUME ITS LOAD CRUSHED: a line's channel (its cylinder about the chord,
/// narrower here than the ball) holds `energy / crush` and a scab's dish (its half ball) its
/// removal's volume, the volume each takes from the chunk's pool, to the millimetre rounding
/// of their radius and ends. The size rule rests on it: a hole is never
/// the size of a chunk still standing, since that volume is a spent pool and recorded as dust. A
/// radius off by a constant factor fails here.
#[test]
fn a_hole_holds_the_volume_its_load_crushed() {
    use std::f32::consts::PI;
    let kind = shipped_house();
    let (e, [c, ..]) = fixture_chunks(&kind);
    let structure = kind.layout.structure(&kind.asset);
    let crush = structure.chunks[c].material.crush;
    let metres = |p: [i16; 3]| Vec3::from_array(p.map(|v| f32::from(v) / 1000.0));

    // Fixture: a thousandth of the pool, whose cylinder about the 0.1 m chord is the narrower for
    // any chunk under 1.7 m³ (DERIVED: under 9πL³/16 crushed).
    let line = line_through_chunk(&structure, across(&kind, e), c, 0.001);
    let [(_, channel)] = holes_of(&kind, &[line], &[])[..] else {
        panic!("one channel");
    };
    let r = f32::from(channel.radius) / 1000.0;
    let length = metres(channel.from).distance(metres(channel.to));
    let crushed = line.3 / crush;
    assert!(
        (crushed / (PI * line.1.distance(line.2))).sqrt() < (0.75 * crushed / PI).cbrt(),
        "fixture: the cylinder is the narrower"
    );
    // DERIVED bounds: the radius rounds by up to half a millimetre, each end by up to half a
    // millimetre per axis (the chord by up to √3 mm).
    Volume {
        held: PI * r * r * length,
        crushed,
        bound: 2.0 * 0.0005 / r + 0.0018 / length,
    }
    .check();

    let (removal, scabs) = scab_on(&structure, c, 0.01);
    let [(_, dish)] = holes_of(&kind, &[], &scabs)[..] else {
        panic!("one dish");
    };
    let r = f32::from(dish.radius) / 1000.0;
    Volume {
        held: 2.0 / 3.0 * PI * r.powi(3),
        crushed: removal[0].crushed,
        bound: 3.0 * 0.0005 / r,
    }
    .check();
}

/// A ROUND'S CHANNEL IS THE CYLINDER IT CROSSED, OPEN ACROSS EACH FACE: a line through a house
/// chunk's centroid at 30° to its element's axis (fixture data) leaves a hole whose capsule holds,
/// on each face the line crosses, every point of the cylinder's ellipse that lies on that face, to
/// the record's millimetre, where the capsule about the bare entry and exit points leaves part of
/// that rim closed. A line that stops inside the chunk keeps its end there, so its far face stays
/// closed. A channel stored from entry to exit, whose rounded ends close a crescent at each
/// oblique rim, fails here; the opening the view draws through a perforated wall rests on it.
#[test]
fn a_channel_is_the_cylinder_it_crossed_open_across_each_face() {
    use std::f32::consts::{PI, TAU};
    let kind = shipped_house();
    let (e, [c, ..]) = fixture_chunks(&kind);
    let block = &kind.layout.blocks[c];
    let structure = kind.layout.structure(&kind.asset);
    let centroid = Vec3::from_array(kind.asset.chunks[kind.layout.chunks[c] as usize].centroid);
    let w = across(&kind, e);
    // Tilted along the chunk's widest direction across the axis, so both ends sit inside their
    // faces with room for the rim.
    let extent = |t: Vec3| {
        let along = || block.points.iter().map(move |p| p.dot(t));
        along().fold(f32::MIN, f32::max) - along().fold(f32::MAX, f32::min)
    };
    let (a, b) = w.any_orthonormal_pair();
    let across = (0..16)
        .map(|k| {
            let phi = k as f32 / 16.0 * PI;
            a * phi.cos() + b * phi.sin()
        })
        .max_by(|x, y| extent(*x).total_cmp(&extent(*y)))
        .expect("sixteen directions");
    let (sin, cos) = 30.0_f32.to_radians().sin_cos();
    let dir = (w * cos + across * sin).normalize();
    let (t0, t1) = block
        .span(centroid - dir * 10.0, dir)
        .expect("the line crosses the chunk");
    let (entry, exit) = (centroid + dir * (t0 - 10.0), centroid + dir * (t1 - 10.0));
    // A 2 cm channel (fixture data): its energy crushes that cylinder about the chord.
    let r = 0.02;
    let energy = PI * r * r * entry.distance(exit) * structure.chunks[c].material.crush;
    let metres = |p: [i16; 3]| centroid + Vec3::from_array(p.map(|v| f32::from(v) / 1000.0));
    let to_segment = |x: Vec3, a: Vec3, b: Vec3| {
        let ab = b - a;
        let s = ((x - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        x.distance(a + ab * s)
    };
    let [(_, channel)] = holes_of(&kind, &[(c, entry, exit, energy)], &[])[..] else {
        panic!("one channel");
    };
    let radius = f32::from(channel.radius) / 1000.0;
    let (from, to) = (metres(channel.from), metres(channel.to));
    let inside = |x: Vec3| block.planes.iter().all(|&(n, o)| n.dot(x) <= o + 1e-4);
    let (e1, e2) = dir.any_orthonormal_pair();
    let mut closed_by_caps = 0;
    for end in [entry, exit] {
        let &(n, o) = block
            .planes
            .iter()
            .max_by(|a, b| (a.0.dot(end) - a.1).total_cmp(&(b.0.dot(end) - b.1)))
            .expect("a hull has planes");
        let mut rim = 0;
        for k in 0..64 {
            let phi = k as f32 / 64.0 * TAU;
            // Where the cylinder's line at angle `phi` about the axis meets the face's plane.
            let base = end + (e1 * phi.cos() + e2 * phi.sin()) * radius;
            let x = base + dir * ((o - n.dot(base)) / n.dot(dir));
            if !inside(x) {
                continue;
            }
            rim += 1;
            assert!(
                to_segment(x, from, to) <= radius + 0.002,
                "the rim at {x} on the face through {end} is open"
            );
            closed_by_caps += usize::from(to_segment(x, entry, exit) > radius + 0.002);
        }
        assert!(rim >= 8, "the face through {end} holds its rim");
    }
    assert!(
        closed_by_caps > 0,
        "the bare entry-to-exit capsule closes part of the rim"
    );

    let rest = (entry + exit) / 2.0;
    let [(_, blind)] = holes_of(&kind, &[(c, entry, rest, energy)], &[])[..] else {
        panic!("one blind channel");
    };
    assert!(
        metres(blind.to).distance(rest) < 0.002,
        "a channel ends where its round came to rest"
    );
    assert!(
        metres(blind.from).distance(entry) > 0.002,
        "and opens past the face it entered"
    );
}

/// A fixture burst's blast energy, J: the 88 mm HE burst's (fixture data).
const FIXTURE_BLAST_J: f32 = 1.47e6;

/// A dynamic cube of brick density on `layer` that collides with nothing, so only a blast moves
/// it: side `side` m at `at` (fixture data).
fn moving_cube(app: &mut App, at: Vec3, side: f32, layer: Layer) -> Entity {
    app.world_mut()
        .spawn((
            RigidBody::Dynamic,
            Position(at),
            Rotation::default(),
            Collider::cuboid(side, side, side),
            ColliderDensity(1845.0),
            CollisionLayers::new([layer], LayerMask::NONE),
        ))
        .id()
}

/// A loose piece: a debris body that is no construction piece.
fn loose_cube(app: &mut App, at: Vec3, side: f32) -> Entity {
    let cube = moving_cube(app, at, side, Layer::Debris);
    app.world_mut()
        .entity_mut(cube)
        .insert(crate::debris::DebrisPiece);
    cube
}

/// Every blast direction whose ray from `origin` meets a collider of `body`, through avian's own
/// cast: the direction, its share of the field, the distance and the normal there.
fn rays_on(app: &mut App, body: Entity, origin: Vec3) -> Vec<(Vec3, f32, f32, Vec3)> {
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut()
        .run_system_once(move |spatial: SpatialQuery, of: Query<&ColliderOf>| {
            fracture::blast_directions()
                .iter()
                .filter_map(|&(dir, share)| {
                    let hit = spatial.cast_ray_predicate(
                        origin,
                        Dir3::new(dir).ok()?,
                        1000.0,
                        true,
                        &SpatialQueryFilter::default(),
                        &|collider| of.get(collider).is_ok_and(|of| of.body == body),
                    )?;
                    Some((dir, share, hit.distance, hit.normal))
                })
                .collect::<Vec<_>>()
        })
        .expect("the cast runs")
}

/// A charge whose peak overpressure a metre out, square on, beats the shipped brick's dynamic
/// compressive strength, J (fixture data: 200 kg TNT-equivalent; DERIVED about 175 MPa there
/// against 86 MPa), so a chunk its rays reach is crushed (Law 1): the witness that they reached
/// it. The 88 mm fixture burst's peak falls under that strength within 0.2 m.
const CRUSHING_BLAST_J: f32 = 200.0 * 4.184e6;

/// Set off the fixture charge at `at`, and run the tick that applies it and the one after.
fn charge(app: &mut App, at: Vec3) {
    set_off(app, at, Blast::of(FIXTURE_BLAST_J, 1e-3, FIT_ONLY_PRODUCTS));
}

/// Set off `blast` at `at`, and run the tick that applies it and the one after.
fn set_off(app: &mut App, at: Vec3, blast: Blast) {
    app.world_mut().trigger(Charge { at, blast });
    app.update();
    app.update();
}

/// Fixture data for ray shielding: one anchored cube, 0.2 m per side. The invariant needs
/// a crushable surface and a blocker, not a house's structural failure search.
fn shielding_cube() -> Arc<ConstructionKind> {
    let registry = crate::substances::SubstanceRegistry::shipped_static();
    let element = schema::Element {
        name: "fixture/cube".to_owned(),
        part: "pier".into(),
        component: 0,
        material: 0,
        surface_frame: schema::SurfaceFrame::Upright,
        hull: [-0.1, 0.1]
            .into_iter()
            .flat_map(|x| [0.0, 0.2].map(|y| [-0.1, 0.1].map(|z| [x, y, z])))
            .flatten()
            .collect(),
        run: [1.0, 0.0],
        chunks: [0, 1],
    };
    let volume = 0.2_f32.powi(3);
    let asset = ConstructionAsset {
        id: "shielding_fixture".to_owned(),
        format: schema::Revision,
        foundation_y_m: 0.0,
        materials: vec!["Brick".to_owned()],
        attachments: vec!["mortared".to_owned()],
        components: vec!["fixture".to_owned()],
        chunks: vec![schema::Chunk {
            element: 0,
            material: 0,
            hull: element
                .points()
                .into_iter()
                .map(|point| point.to_array())
                .collect(),
            volume_m3: volume,
            centroid: [0.0, 0.1, 0.0],
            mass_kg: volume * Material::of(registry, "Brick").unwrap().unwrap().density,
        }],
        elements: vec![element],
        joints: Vec::new(),
        anchors: vec![schema::Anchor {
            chunk: 0,
            attachment: 0,
            area_m2: 0.04,
            centroid: [0.0; 3],
        }],
    };
    Arc::new(
        crate::construction::tests::resolved(&asset.id, &ron::ser::to_string(&asset).unwrap())
            .unwrap(),
    )
}

/// A BLAST RAY THAT STOPS ON A MOVING BODY PUSHES IT BY ITS SHARE AND DEPOSITS NOTHING: a loose
/// piece, or a dynamic body that is no piece (a launched turret's stand-in), between a fixture burst
/// and a standing fixture chunk leaves with the momentum of the rays that meet it, each its
/// share's reflected impulse at the distance and on the face avian's cast gives ([`Blast::push`]),
/// and the chunk it shades keeps its full pool, though the same burst crushes it with nothing
/// there ([`CRUSHING_BLAST_J`]).
/// A partial shadow leaves the other fixture rays free to wear the chunk. A body's armour
/// volume is no surface: the rays pass it and wear the chunk. A ray that pushed a
/// body and went on into the wall, a push of the wrong share, distance or face, a moving body the
/// rays pass through, or one they meet by kind rather than by being a moving body, fails here;
/// every rubble pile and hull a blast meets rests on it.
#[test]
fn a_ray_that_stops_on_a_moving_body_pushes_it_by_its_share_and_deposits_nothing() {
    let kind = shielding_cube();
    let (e, c) = (0, 0);
    let (near, w, _) = through(&kind, e, c, 0.0);
    // The burst a metre before the chunk's near face, the body half-way (fixture data).
    let origin = near - *w * 0.5;
    let blast = Blast::of(CRUSHING_BLAST_J, 1e-3, FIT_ONLY_PRODUCTS);
    let after = |spawn: Option<&dyn Fn(&mut App) -> Entity>| {
        let (mut app, root) = composed_kind(false, &kind);
        let body = spawn.map(|spawn| spawn(&mut app));
        app.update();
        app.update();
        // The fixture stands at the origin at unit scale, so its frame is the world.
        // Keep rays that meet the body before the fixture surface.
        let intact = Shape::intact(&kind.layout);
        let rays: Vec<_> = body.map_or_else(Vec::new, |body| {
            rays_on(&mut app, body, origin)
                .into_iter()
                .filter(|&(dir, _, d, _)| {
                    first_chunk(&kind.layout, &intact, true, origin, dir).is_none_or(|(_, t)| t > d)
                })
                .collect()
        });
        let aimed = fracture::blast_directions()
            .iter()
            .filter(|sample| first_chunk(&kind.layout, &intact, true, origin, sample.0).is_some())
            .count();
        let shadowed = rays
            .iter()
            .filter(|ray| first_chunk(&kind.layout, &intact, true, origin, ray.0).is_some())
            .count();
        let expected: Vec3 = rays
            .iter()
            .map(|&(dir, share, d, normal)| blast.push(share, d, dir, normal))
            .sum();
        set_off(&mut app, origin, blast);
        let momentum = body.map_or(Vec3::ZERO, |body| {
            let world = app.world();
            world.get::<ComputedMass>(body).unwrap().value()
                * world.get::<LinearVelocity>(body).unwrap().0
        });
        let breakage = app.world().get::<Breakage>(root).unwrap();
        let live = &breakage.live;
        let wears = live.state.pool[c] < fracture::full_pool(&live.structure.chunks[c]);
        (rays.len(), momentum, expected, shadowed, aimed, wears)
    };
    let (.., bare) = after(None);
    assert!(bare, "with nothing there the burst crushes the chunk");
    let piece = |app: &mut App| loose_cube(app, near, 0.4);
    let other = |app: &mut App| moving_cube(app, near, 0.4, Layer::Vehicle);
    for spawn in [&piece as &dyn Fn(&mut App) -> Entity, &other] {
        let (rays, momentum, expected, shadowed, aimed, wears) = after(Some(spawn));
        assert_eq!(shadowed, aimed, "the large body shades every fixture ray");
        assert!(rays > 0, "the body is in the field");
        assert!(
            (momentum - expected).length() <= 1e-3 * expected.length(),
            "the body leaves with {momentum}, its rays pushed {expected}"
        );
        assert!(!wears, "the shaded chunk takes nothing");
    }
    // Fixture: a smaller body covers only part of the cube's angular silhouette. Rays
    // outside that shadow still wear the surface; one stopped ray cannot suppress the field.
    let partial = |app: &mut App| loose_cube(app, near, 0.05);
    let (rays, momentum, expected, shadowed, aimed, wears) = after(Some(&partial));
    assert!(
        shadowed > 0 && shadowed < aimed,
        "the body shades some fixture rays and leaves others open"
    );
    assert!(rays > 0 && (momentum - expected).length() <= 1e-3 * expected.length());
    assert!(
        wears,
        "rays outside the body's shadow still reach the chunk"
    );

    let armour = |app: &mut App| moving_cube(app, near, 0.4, Layer::Armor);
    let (rays, momentum, _, _, _, wears) = after(Some(&armour));
    assert!(rays > 0, "the armour volume is in the field");
    assert_eq!(momentum, Vec3::ZERO, "an armour volume takes no push");
    assert!(wears, "and the rays pass it to the chunk");
}

/// A LOOSE PIECE SHADOWED BY A STANDING CHUNK TAKES NOTHING: a fixture burst half a metre before a
/// house wall pushes a loose cube on its own side and leaves the same cube behind the wall, where
/// every ray toward it meets a standing chunk first, at rest. Pieces tested ahead of the chunks, or
/// a ray that passes a standing chunk to the piece behind it, fail here.
#[test]
fn a_loose_piece_shadowed_by_a_standing_chunk_takes_nothing() {
    let kind = shipped_house();
    let (e, [c, ..]) = fixture_chunks(&kind);
    let (origin, w, reach) = through(&kind, e, c, 0.0);
    // Each cube 0.3 m past the wall's far face, or as far out on the burst's side (fixture data).
    let out = reach + 0.3;
    let (mut app, _) = composed(false);
    let behind = loose_cube(&mut app, origin + *w * out, 0.1);
    let open = loose_cube(&mut app, origin - *w * out, 0.1);
    app.update();
    app.update();
    assert!(
        !rays_on(&mut app, behind, origin).is_empty(),
        "the cube behind the wall is in the field"
    );
    charge(&mut app, origin);
    let speed = |body: Entity| app.world().get::<LinearVelocity>(body).unwrap().length();
    assert!(speed(open) > 0.0, "the burst pushes the cube on its side");
    assert_eq!(speed(behind), 0.0, "the wall shades the cube behind it");
}

/// THE GROUND STOPS A BLAST'S RAYS, AND A BODY HOLDING THE BURST SHADES NOTHING: a loose cube on a
/// fixture burst's side of a crushable surface, pushed with nothing between, takes nothing behind a static
/// slab on the ground's layer (the layer of the ground and of a standing tree); and a burst inside
/// a dynamic body's proxy still crushes the chunk it faces ([`CRUSHING_BLAST_J`]). Rays that pass
/// the ground (a house below the horizon taking a push), or a field blanked at 0 m by the body it
/// bursts in, fail here.
#[test]
fn the_ground_stops_a_blast_and_a_body_holding_the_burst_shades_nothing() {
    let kind = shielding_cube();
    let (e, c) = (0, 0);
    let (origin, w, reach) = through(&kind, e, c, 0.0);
    let out = reach + 0.3;
    let speed_of_open = |slab: bool| {
        let (mut app, _) = composed_kind(false, &kind);
        let open = loose_cube(&mut app, origin - *w * out, 0.1);
        if slab {
            // A 5 cm slab 4 m square across `w`, half-way to the cube (fixture geometry).
            app.world_mut().spawn((
                RigidBody::Static,
                Position(origin - *w * (out / 2.0)),
                Rotation(Quat::from_rotation_arc(Vec3::X, *w)),
                Collider::cuboid(0.05, 4.0, 4.0),
                CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
            ));
        }
        app.update();
        app.update();
        charge(&mut app, origin);
        app.world().get::<LinearVelocity>(open).unwrap().length()
    };
    assert!(
        speed_of_open(false) > 0.0,
        "with nothing between, the cube is pushed"
    );
    assert_eq!(speed_of_open(true), 0.0, "the ground's layer shades it");

    let (mut app, root) = composed_kind(false, &kind);
    moving_cube(&mut app, origin, 0.4, Layer::Vehicle);
    app.update();
    app.update();
    set_off(
        &mut app,
        origin,
        Blast::of(CRUSHING_BLAST_J, 1e-3, FIT_ONLY_PRODUCTS),
    );
    let breakage = app.world().get::<Breakage>(root).unwrap();
    let live = &breakage.live;
    assert!(
        live.state.pool[c] < fracture::full_pool(&live.structure.chunks[c]),
        "the body holding the burst shades nothing"
    );
}

/// A RESTING LOOSE PIECE MOVES TO A BLAST: a construction piece asleep on a slab is woken by a
/// fixture burst beside it, and leaves away from the burst. An impulse held back from a sleeping
/// body fails here; rubble settled for most of a match relies on it.
#[test]
fn a_resting_loose_piece_moves_to_a_blast() {
    let (mut app, _) = composed(false);
    app.insert_resource(Gravity(Vec3::NEG_Y * 9.81));
    let kind = shipped_house();
    let (_, [c, ..]) = fixture_chunks(&kind);
    let live = Live::new(&kind);
    {
        let world = app.world_mut();
        world.spawn((
            RigidBody::Static,
            Position(Vec3::new(30.0, -8.5, 0.0)),
            Collider::cuboid(40.0, 1.0, 40.0),
            CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
        ));
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        spawn_piece(
            &mut commands,
            &kind,
            (3, Transform::from_xyz(30.0, 0.0, 0.0)),
            &[c],
            launch(&kind, &live, &[c], &[]),
        );
        queue.apply(world);
    }
    let piece = app
        .world_mut()
        .query_filtered::<Entity, With<Piece>>()
        .single(app.world())
        .expect("one piece");
    (0..1280)
        .find(|_| {
            app.update();
            app.world().get::<Sleeping>(piece).is_some()
        })
        .expect("the piece came to rest within 20 s");
    let at = app.world().get::<Position>(piece).unwrap().0;
    charge(&mut app, at + Vec3::X * 0.8);
    assert!(
        app.world().get::<Sleeping>(piece).is_none(),
        "the burst wakes the piece"
    );
    let velocity = app.world().get::<LinearVelocity>(piece).unwrap().0;
    assert!(
        velocity.x < 0.0,
        "it leaves away from the burst: {velocity}"
    );
}

/// The game's environment destruction: a loose piece that is no construction piece, asleep on the
/// ground, moves to a blast beside it: the burst's rays push it, and the push wakes it.
#[test]
fn a_sleeping_loose_piece_moves_to_a_blast() {
    let (mut app, _) = composed(false);
    app.insert_resource(Gravity(Vec3::NEG_Y * 9.81));
    // Fixture: a ground slab clear of the house, and a 0.4 m loose cube resting on it.
    app.world_mut().spawn((
        RigidBody::Static,
        Position(Vec3::new(30.0, -8.5, 0.0)),
        Collider::cuboid(40.0, 1.0, 40.0),
        CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
    ));
    let side = 0.4;
    let piece = app
        .world_mut()
        .spawn((
            RigidBody::Dynamic,
            Position(Vec3::new(30.0, -8.0 + side / 2.0, 0.0)),
            Rotation::default(),
            Collider::cuboid(side, side, side),
            ColliderDensity(1845.0),
            piece_layers(),
            crate::debris::DebrisPiece,
        ))
        .id();
    (0..1280)
        .find(|_| {
            app.update();
            app.world().get::<Sleeping>(piece).is_some()
        })
        .expect("the piece came to rest within 20 s");
    let at = app.world().get::<Position>(piece).unwrap().0;
    charge(&mut app, at + Vec3::X * 0.8);
    assert!(
        app.world().get::<Sleeping>(piece).is_none(),
        "the burst wakes the piece"
    );
    let velocity = app.world().get::<LinearVelocity>(piece).unwrap().0;
    assert!(
        velocity.x < 0.0,
        "it leaves away from the burst: {velocity}"
    );
}

/// The side of the fixture's cubes, m (fixture data).
const CUBE_SIDE: f32 = 0.4;

/// A dynamic cube of [`CUBE_SIDE`] at brick density, colliding as a loose piece does, centred at
/// `at` and moving at `velocity` (fixture data).
fn contact_cube(app: &mut App, at: Vec3, velocity: Vec3) -> Entity {
    app.world_mut()
        .spawn((
            RigidBody::Dynamic,
            Position(at),
            Rotation::default(),
            Collider::cuboid(CUBE_SIDE, CUBE_SIDE, CUBE_SIDE),
            ColliderDensity(1845.0),
            piece_layers(),
            LinearVelocity(velocity),
        ))
        .id()
}

/// The game's building model: a standing construction hears no contact. A body asleep on it and one
/// a force holds pressed against it, awake in the solver every step, ask nothing of its joints and
/// change nothing of it; what a body does to standing matter is the contact law's to judge
/// ([`bounded`]). Mutant: any contact, awake or resting, entered as a change.
/// Fixture: a column, a 400 N press down on its crown and one along +x on its side.
#[test]
fn a_standing_structure_hears_no_contact() {
    let kind = column_construction();
    let (mut app, root) = composed_kind(false, &kind);
    for _ in 0..3 {
        app.update();
    }
    let top = kind.layout.blocks.last().unwrap();
    let centre = (top.min + top.max) / 2.0;
    let gap = CUBE_SIDE / 2.0 + 0.002;
    let resting = contact_cube(&mut app, centre.with_y(top.max.y + gap), Vec3::ZERO);
    let pressed = contact_cube(&mut app, centre.with_x(top.min.x - gap), Vec3::ZERO);
    for (cube, force) in [(resting, Vec3::NEG_Y), (pressed, Vec3::X)] {
        app.world_mut()
            .entity_mut(cube)
            .insert(ConstantForce(force * 400.0));
    }
    app.world_mut().entity_mut(pressed).insert(SleepingDisabled);
    let mut slept = false;
    for tick in 0..crate::sim_tick::seconds(10) {
        app.update();
        assert!(asking(&app, root).idle(), "tick {tick}");
        let held = |cube| {
            (app.world()
                .resource::<ContactTransfers>()
                .groups()
                .flatten())
            .any(|point| point.reference == root && point.other == cube)
        };
        slept |= app.world().get::<Sleeping>(resting).is_some() && held(pressed);
    }
    assert!(
        slept,
        "the fixture rests one body on the column while the solver holds the other against it"
    );
    assert!(app.world().resource::<Record>().entries.is_empty());
}

/// The game's environment destruction: what the joints of a placed construction cannot hold leaves as
/// anything leaves, a body of its own with the joints it left by recorded separated, in the tick
/// after the asking; until then the owner stands as last judged, and the answer itself asks nothing.
/// Relied on by everything that takes a construction's support away. Mutants: a change nobody asks
/// about; an answer laid on nothing; what an answer lets go marked as a change.
/// An answer that is ticks late leaves the owner standing until the tick it ends in, and a change that
/// came meanwhile is asked about in that tick. Mutant: an answer read before it ended, or dropped for
/// the later change.
/// Fixture: a wall two courses high and two cells long, a cell of the lower course dust and the one
/// over it cracked from its neighbour: one upright face, which nothing presses.
#[test]
fn what_the_joints_cannot_hold_leaves_as_a_body() {
    for late in [0, 5] {
        what_leaves_after(late);
    }
}

/// [`what_the_joints_cannot_hold_leaves_as_a_body`], its answer `late` ticks late.
fn what_leaves_after(late: u32) {
    let upright = crate::construction::schema::SurfaceFrame::Upright;
    let size = Vec3::new(1.0, 1.0, 0.25);
    let kind = crate::construction::tests::wall_construction(size, [2, 2, 1], "Brick", upright);
    let (under, over) = (1, 3);
    let (mut app, root) = composed_kind(false, &kind);
    for _ in 0..3 {
        app.update();
    }
    let structure = kind.structure.clone();
    let mut owner = app.world_mut().get_mut::<Breakage>(root).unwrap();
    owner.live.state.fate[under] = Fate::Dust;
    let held: Vec<usize> = (0..structure.joints.len())
        .filter(|&j| joins(&structure.joints[j], over) && !joins(&structure.joints[j], under))
        .collect();
    let [held] = held[..] else {
        panic!("fixture: the cell has one neighbour in its course");
    };
    owner.live.state.cracked[held] = true;
    app.world_mut().resource_mut::<Queue>().0.push(RawDeposit {
        changed: vec![root],
        ..default()
    });
    app.update();
    let fate = |app: &App| app.world().get::<Breakage>(root).unwrap().live.state.fate[over];
    assert_eq!(fate(&app), Fate::Standing, "its answer is out");
    assert!(!asking(&app, root).idle());
    if late > 0 {
        app.insert_resource(LateAnswers);
        let mut owner = app.world_mut().get_mut::<Breakage>(root).unwrap();
        let Hold::Placed(placed) = &mut owner.hold else {
            panic!("a placed construction");
        };
        let tell = placed.asking.held();
        for _ in 0..late {
            app.world_mut().resource_mut::<Queue>().0.push(RawDeposit {
                changed: vec![root],
                ..default()
            });
            app.update();
            assert_eq!(fate(&app), Fate::Standing, "its answer is still out");
        }
        tell.try_send(()).unwrap();
        app.world_mut().remove_resource::<LateAnswers>();
    }
    app.update();
    assert_eq!(fate(&app), Fate::Fallen);
    assert_eq!(
        asking(&app, root).idle(),
        late == 0,
        "an answer asks nothing"
    );
    app.update();
    assert!(asking(&app, root).idle());
    let record = &app.world().resource::<Record>().entries;
    let events: Vec<Event> = record.iter().map(|entry| entry.event).collect();
    assert_eq!(events, [Event::Separate(RecordJoint(structure.wire(held)))]);
    let world = app.world_mut();
    let pieces: Vec<Vec<u16>> = (world.query::<&Piece>().iter(world))
        .map(|piece| piece.chunks.clone())
        .collect();
    assert_eq!(pieces, [[over as u16]]);
}

/// The game's environment destruction: an answer is laid on what still stands when it enters. Of a
/// column let go cube by cube from its base, whose top cube is dust since the asking, the middle one
/// leaves by the joint below it; the joint to the dust is no event of its own. Mutant: every joint
/// of the answer parted and recorded.
#[test]
fn an_answer_is_laid_on_what_still_stands() {
    let kind = column_construction();
    let mut live = Live::new(&kind);
    let seams = (0..kind.structure.joints.len())
        .filter(|&j| matches!(kind.structure.joints[j].b, Side::Chunk(_)));
    let (above, below): (Vec<usize>, Vec<usize>) =
        seams.partition(|&j| joins(&kind.structure.joints[j], 2));
    let (&[above], &[below]) = (&above[..], &below[..]) else {
        panic!("fixture: a column of three cubes has two seams");
    };
    let gone = fracture::carry::Gone {
        blocks: vec![1, 2],
        joints: vec![below.min(above), below.max(above)],
    };
    live.state.fate[2] = Fate::Dust;
    let judge = Judge::Answer {
        gone: Some(&gone),
        changed: false,
    };
    let changes = run_laws(&kind.layout.element_of, &mut live, judge, &[], Vec::new());
    let separate = Event::Separate(RecordJoint(live.structure.wire(below)));
    assert_eq!(changes.events, [separate]);
    assert_eq!(changes.groups, [(ChunkGroup::new(vec![1]), Vec::new())]);
    assert!(!changes.asks, "an answer is no change");
}

/// A construction on ground of its own, which no load gate asked about, is asked at its first tick.
/// Relied on by every site off level ground. Mutant: every site taken as its kind was found.
#[test]
fn a_site_on_its_own_ground_is_asked_at_its_first_tick() {
    let (kind, grid, pose) = crate::construction::tests::footed_wall();
    let (mut app, root) = composed_at(false, &kind, pose, Site::Terrain(&grid, pose));
    assert!(asking(&app, root).due());
    for _ in 0..3 {
        app.update();
    }
    assert!(asking(&app, root).idle());
}

/// The game's damage model delivers each march before its shell despawns. Construction deposits
/// rely on that ordering: a missing shell is a bug, never permission to discard delivered lines.
#[test]
#[should_panic(expected = "ShellMarched is observed before its shell despawns")]
fn a_march_without_its_shell_is_a_bug() {
    let mut app = App::new();
    app.init_resource::<Queue>().add_observer(read_shell);
    app.world_mut().trigger(ShellMarched {
        shell: Entity::PLACEHOLDER,
        marks_from: 0,
        cones_from: 0,
        lines: Vec::new(),
        burst: None,
    });
}

/// DEGENERATE CHUNK HULLS ARE REFUSED BEFORE PLAY (the game's environment destruction model).
/// Launch and collider reconciliation rely on solid baked hulls; four coplanar corners or a
/// nonfinite corner must fail the load gate naming the field and what must change, rather than
/// panic on contact.
#[test]
fn degenerate_chunk_hulls_are_refused_before_play() {
    let kind = shipped_house();
    let masonry: Vec<Option<fracture::Unlaid>> = kind
        .asset
        .materials
        .iter()
        .map(|name| {
            Material::of(crate::substances::SubstanceRegistry::shipped_static(), name).unwrap()
        })
        .collect();
    let attachments = Attachments::shipped_static();
    let c = kind.layout.chunks[0] as usize;
    for hull in [
        vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
        ],
        vec![[f32::NAN, 0.0, 0.0]; 4],
    ] {
        let mut asset = kind.asset.clone();
        asset.chunks[c].hull = hull;
        let error = Layout::of(&asset, &masonry, attachments).unwrap_err();
        assert!(
            error.contains(&format!("chunks[{c}].hull")) && error.contains("its hull must be"),
            "{error}"
        );
    }
}

/// The game's environment destruction model reads reconstructed law blocks, not only the
/// collider. A slab half as thick as the law's plane tolerance ([`fracture::ON_PLANE`]) remains a
/// convex collider, but a plane on one face would hold the other; neither chunk nor element
/// geometry may reach play so. Fixture: an 8 cm square.
#[test]
fn collider_valid_hulls_with_collapsed_law_boundaries_are_refused_at_load() {
    let kind = shipped_house();
    let registry = crate::substances::SubstanceRegistry::shipped_static();
    let masonry = kind
        .asset
        .materials
        .iter()
        .map(|name| Material::of(registry, name).unwrap())
        .collect::<Vec<_>>();
    let thin = (0..8)
        .map(|i| {
            [
                [0.0, 0.08][i & 1],
                [0.0, 0.08][(i >> 1) & 1],
                [0.0, fracture::ON_PLANE / 2.0][i >> 2],
            ]
        })
        .collect::<Vec<_>>();
    assert!(
        Collider::convex_hull(
            &thin
                .iter()
                .copied()
                .map(Vec3::from_array)
                .collect::<Vec<_>>()
        )
        .is_some(),
        "the fixture must reach the law-block gate"
    );
    let c = kind.layout.chunks[0] as usize;
    let e = usize::from(kind.asset.chunks[c].element);
    for chunk in [true, false] {
        let mut asset = kind.asset.clone();
        let field = if chunk {
            asset.chunks[c].hull = thin.clone();
            format!("chunks[{c}].hull")
        } else {
            asset.elements[e].hull = thin.clone();
            format!("elements[{e}].hull")
        };
        let Err(error) = Layout::of(&asset, &masonry, Attachments::shipped_static()) else {
            panic!("collider admission must also certify the law boundary");
        };
        for required in [field.as_str(), "law block", "its hull must be"] {
            assert!(error.contains(required), "{error}");
        }
    }
}

/// A JOINT WHOSE CHUNKS LIE ON ONE SIDE OF ITS FACE IS REFUSED BEFORE PLAY (the game's
/// environment destruction model): the joint law reads each side's lever toward its own chunk
/// (`fracture::bondsolve::joint_edge`), which such a joint would turn negative in play. Fixture:
/// the shipped house's first joint, its second chunk's centroid moved onto its first's. Mutant:
/// a gate without the side check loads it.
#[test]
fn a_joint_whose_chunks_lie_on_one_side_of_it_is_refused_before_play() {
    let kind = shipped_house();
    let registry = crate::substances::SubstanceRegistry::shipped_static();
    let masonry = (kind.asset.materials.iter())
        .map(|name| Material::of(registry, name).unwrap())
        .collect::<Vec<_>>();
    let mut asset = kind.asset.clone();
    let (a, b) = (asset.joints[0].a, asset.joints[0].b);
    asset.chunks[b as usize].centroid = asset.chunks[a as usize].centroid;
    let error = Layout::of(&asset, &masonry, Attachments::shipped_static()).unwrap_err();
    assert!(
        error.contains(&format!("chunks {a} and {b} lie on one side")),
        "{error}"
    );
}

/// A BURST WHOSE TIP TOUCHES A FACE CRUSHES IT FROM THE FILLER CENTRE (the game's environment
/// destruction model). The live shell observer must preserve the authored origin and radius
/// through the deposit queue; a tip-origin field or zero-area contact patch fails here. The
/// contact crater relies on it. The round and house are ASSUMED fixture data, the filler set as near
/// the face as twice its own radius; the pass condition is the generic Law 1 threshold, not a
/// particular breach or tank.
#[test]
fn a_burst_touching_a_face_crushes_it_from_its_filler_center() {
    let (mut app, root) = composed(false);
    let kind = shipped_house();
    let (element, [chunk, ..]) = fixture_chunks(&kind);
    let (ahead, axis, _) = through(&kind, element, chunk, 0.0);
    let tip = ahead + axis * 0.5;
    let burst = crate::tank::WeaponRound::resolve("88mm_HE")
        .unwrap()
        .round
        .burst
        .unwrap();
    let burst = crate::ballistics::burst::Burst {
        filler_setback: 2.0 * burst.charge_radius,
        ..burst
    };
    let field_origin = burst.filler_center(tip, axis);
    let blast = Blast::of(burst.blast, burst.charge_radius, burst.products_momentum());
    assert!(
        blast.peak_pressure(burst.filler_setback, 1.0)
            > kind.layout.materials[chunk].compaction.strength,
        "the fixture field exceeds the material's crush threshold"
    );
    let shell = app
        .world_mut()
        .spawn(PenetrationMarks {
            log: vec![ArmourMark::Burst {
                at: tip,
                field_origin,
                speed: 0.0,
                after: 0.0,
                sideways: burst.sideways_speed,
                nose: burst.nose.mass,
                tank: None,
                inside: None,
            }],
            ..default()
        })
        .id();
    app.world_mut().trigger(ShellMarched {
        shell,
        marks_from: 0,
        cones_from: 0,
        lines: Vec::new(),
        burst: Some(burst),
    });
    let queued = app.world().resource::<Queue>();
    assert_eq!(queued.0.len(), 1);
    assert_eq!(queued.0[0].blast, Some((field_origin, blast)));
    app.update();
    app.update();
    let live = &app.world().get::<Breakage>(root).unwrap().live;
    assert!(
        live.state.pool[chunk] < fracture::full_pool(&live.structure.chunks[chunk]),
        "a contacting burst crushes the face above its material threshold"
    );
    app.world_mut().despawn(shell);
}

/// A BURST OR CONE THROWN INSIDE A TANK'S BOX LOADS NO CONSTRUCTION (the game's damage model): its
/// blast is never cast and no construction takes its rays, so nothing outside the box is loaded
/// (`ballistics::resolve::FieldReach::of_box`). The same burst and cone thrown in the open queue
/// the blast, the casing's rays and the cone's. A mutant reading the blast or a ray of a field the
/// march marked inside a tank fails it. The round and the ray ends are fixture data.
#[test]
fn a_burst_or_cone_inside_a_tank_box_loads_no_construction() {
    use crate::ballistics::spall_cone::FieldDescriptor;
    use crate::ballistics::{BurstField, SpallCone, SpallMarks, SpallRay};
    let (mut app, _) = composed(false);
    let burst = crate::tank::WeaponRound::resolve("88mm_HE")
        .unwrap()
        .round
        .burst
        .unwrap();
    let tank = app.world_mut().spawn_empty().id();
    let ray = SpallRay {
        direction: Dir3::X,
        end: Vec3::X,
        strength: 1.0,
        doses: Vec::new(),
    };
    for inside in [Some(tank), None] {
        let shell = app
            .world_mut()
            .spawn((
                PenetrationMarks {
                    log: vec![ArmourMark::Burst {
                        at: Vec3::ZERO,
                        field_origin: Vec3::ZERO,
                        speed: 0.0,
                        after: 0.0,
                        sideways: burst.sideways_speed,
                        nose: burst.nose.mass,
                        tank: Some(tank),
                        inside,
                    }],
                    ..default()
                },
                SpallMarks {
                    cones: vec![SpallCone {
                        inside,
                        origin: Vec3::ZERO,
                        axis: Dir3::X,
                        field: FieldDescriptor::ball(0.0),
                        strength: 1.0,
                        in_contact: false,
                        rays: vec![ray.clone()],
                    }],
                    burst: Some(BurstField {
                        origin: Vec3::ZERO,
                        axis: Dir3::X,
                        field: FieldDescriptor::ball(0.0),
                        strength: 1.0,
                        rays: vec![ray.clone()],
                    }),
                },
            ))
            .id();
        app.world_mut().trigger(ShellMarched {
            shell,
            marks_from: 0,
            cones_from: 0,
            lines: Vec::new(),
            burst: Some(burst),
        });
        let queued = std::mem::take(&mut app.world_mut().resource_mut::<Queue>().0);
        let (blasts, rays) = (
            queued
                .iter()
                .filter(|deposit| deposit.blast.is_some())
                .count(),
            queued
                .iter()
                .map(|deposit| deposit.rays.len())
                .sum::<usize>(),
        );
        if inside.is_some() {
            assert_eq!(
                (blasts, rays),
                (0, 0),
                "a field inside a tank's box loads nothing"
            );
        } else {
            assert_eq!(
                (blasts, rays),
                (1, 2),
                "the blast, the casing's ray and the cone's"
            );
        }
        app.world_mut().despawn(shell);
    }
}

/// A LAUNCH SUMS THE MASS BAKED AT LOAD AS THE CHUNKS' OWN HULLS WOULD GIVE IT. A collapse must
/// not build a hull per chunk on the tick it falls, so [`launch`] reads each chunk's properties
/// from load; a departed group's body relies on them being the hulls'. A mutant shifting them by
/// the wrong offset moves the centre of mass and every lever arm taken about it.
#[test]
fn a_launch_from_baked_chunk_mass_matches_the_chunks_hulls() {
    use avian3d::dynamics::rigid_body::mass_properties::bevy_heavy::{
        ComputeMassProperties3d, MassProperties3d,
    };
    let kind = shipped_house();
    let live = Live::new(&kind);
    // A clear chunk's hull is the kind's; a footed one's is its site's part's.
    let group: Vec<usize> = kind.structure.clear().take(64).collect();
    let baked = launch(&kind, &live, &group, &[]);
    let hulls = group
        .iter()
        .map(|&c| {
            chunk_collider(&kind, c, baked.centroid)
                .mass_properties(kind.structure.chunks[c].material.density)
        })
        .fold(MassProperties3d::default(), |sum, part| sum + part);
    let (a, b) = (baked.mass_properties, hulls);
    // DERIVED allowance: f32 rounding of a 64-term sum of hull properties.
    assert!((a.mass - b.mass).abs() <= 1e-3 * b.mass);
    assert!(a.center_of_mass.distance(b.center_of_mass) <= 1e-3);
    let (ia, ib) = (
        a.angular_inertia_tensor().to_mat3(),
        b.angular_inertia_tensor().to_mat3(),
    );
    assert!(
        (ia - ib)
            .to_cols_array()
            .iter()
            .all(|d| d.abs() <= 1e-3 * ib.x_axis.x.abs())
    );
}

/// THE GAME'S CASING LOADS CARRY ONE PHYSICAL ENERGY BUDGET AND ITS EJECTION MOMENTUM.
/// The environment adapter must not amplify physical transport with the HP field's
/// potency, nor lose a contact ray's direction. Both the wall's volume pool and its launch rely
/// on it. ASSUMED fixture round, angular profiles and stop points; no particular breach is pinned.
#[test]
fn casing_loads_count_each_joule_once_and_carry_their_ejection_momentum() {
    use crate::ballistics::burst::{Burst, BurstInputs};
    use crate::ballistics::spall_cone::FieldDescriptor;
    use crate::ballistics::{BurstField, RoundBody, SpallRay};
    let body = RoundBody {
        mass: 10.0,
        caliber: 0.088,
        nose_factor: 0.5,
    };
    let inputs = BurstInputs {
        trigger: crate::rounds::fuze::Trigger::Impact {
            sensitivity_n: 30.0,
        },
        delay: 0.0,
        core_mass: 0.06,
        core_density: 1650.0,
        speed_constant: 2680.0,
        chemical_energy: 4.184e6,
        ahead_mass: 8.0,
        ahead_width: 0.07,
        base_mass: 0.33,
        filler_setback: 0.18,
    };
    let burst = Burst::derived(body, &inputs).unwrap();
    let driven = inputs.casing_mass(body).unwrap();
    // ASSUMED capacity fixture: finite energy and finite momentum must not overflow the
    // intermediate doubling of the energy. The adapter's datatype gate relies on it.
    let large = Burst {
        energy: f32::MAX * 0.75,
        sideways_speed: 1000.0,
        ..burst
    };
    let field = BurstField {
        origin: Vec3::ZERO,
        axis: Dir3::Z,
        field: FieldDescriptor::ball(0.0),
        strength: 1.0,
        rays: vec![SpallRay {
            direction: Dir3::X,
            end: Vec3::ZERO,
            strength: 1.0,
            doses: Vec::new(),
        }],
    };
    let payload = RayDeposit::casing(&field, &large);
    let expected = (2.0 * f64::from(large.energy) / f64::from(large.sideways_speed)) as f32;
    assert!(payload[0].blow.is_finite());
    assert_eq!(payload[0].blow, Vec3::X * expected);
    for potency in [1.0_f32, 9.0] {
        let field = BurstField {
            origin: Vec3::ZERO,
            axis: Dir3::Z,
            field: FieldDescriptor::ball(0.0),
            strength: burst.energy * potency,
            rays: vec![
                SpallRay {
                    direction: Dir3::X,
                    end: Vec3::ZERO,
                    strength: 2.0 * potency,
                    doses: Vec::new(),
                },
                SpallRay {
                    direction: Dir3::Y,
                    end: Vec3::new(1.0, 2.0, 3.0),
                    strength: 6.0 * potency,
                    doses: Vec::new(),
                },
            ],
        };
        let rays = RayDeposit::casing(&field, &burst);
        let energy: f64 = rays.iter().map(|ray| f64::from(ray.energy)).sum();
        let chemistry = inputs.core_mass * inputs.chemical_energy;
        assert!(
            ((energy + f64::from(burst.blast)) / chemistry - 1.0).abs()
                <= 2.0 * f64::from(f32::EPSILON)
        );
        let momentum: f64 = rays.iter().map(|ray| f64::from(ray.blow.length())).sum();
        assert!(
            (momentum / (driven * f64::from(burst.sideways_speed)) - 1.0).abs()
                <= 2.0 * f64::from(f32::EPSILON)
        );
        assert!(
            rays[0].blow.x > 0.0 && rays[0].end == Vec3::ZERO,
            "a contact stop retains the emitted direction and momentum"
        );
        let (mut app, _) = composed(false);
        let shell = app
            .world_mut()
            .spawn((
                PenetrationMarks::default(),
                SpallMarks {
                    burst: Some(field),
                    ..default()
                },
            ))
            .id();
        app.world_mut().trigger(ShellMarched {
            shell,
            marks_from: 0,
            cones_from: 0,
            lines: Vec::new(),
            burst: Some(burst),
        });
        let queue = app.world().resource::<Queue>();
        assert_eq!(queue.0.len(), 1);
        let delivered: Vec3 = queue.0[0].rays.iter().map(|ray| ray.blow).sum();
        let expected: Vec3 = rays.iter().map(|ray| ray.blow).sum();
        assert_eq!(
            delivered, expected,
            "the live shell observer queues the physical blow"
        );
        app.world_mut().despawn(shell);
    }
}

/// ASSUMED geometry fixture selected by class: three neighbours in one element, a chain joined by
/// two seams, the ends not touching. The data supplies every hull and mass.
fn landing_slab() -> (Arc<ConstructionKind>, ChunkGroup) {
    let mut kind = (*shipped_house()).clone();
    let structure = kind.structure.clone();
    let joined = |a: usize, b: usize| {
        structure.joints.iter().any(|joint| {
            joint.b == Side::Chunk(b) && joint.a == a || joint.b == Side::Chunk(a) && joint.a == b
        })
    };
    // Matter level ground leaves clear: no chunk the soil holds leaves.
    let open = |c: usize| structure.footing(c) == fracture::Footing::Clear;
    let chosen = (0..structure.chunks.len()).find_map(|b| {
        let e = kind.layout.element_of[b];
        let mut ends = kind
            .layout
            .chunks_of(usize::from(e))
            .filter(|&c| c != b && open(c) && joined(b, c));
        let a = ends.next()?;
        let c = ends.find(|&c| !joined(a, c))?;
        let mut group = vec![a, b, c];
        group.sort_unstable();
        open(b).then_some(group)
    });
    let group = chosen.expect("the fixture asset contains a row of three chunks");
    let mut internal = 0;
    for joint in &mut kind.layout.joints {
        if let Side::Chunk(b) = joint.b
            && group.contains(&joint.a)
            && group.contains(&b)
        {
            let mut seam = joint.seam().expect("the row has bonded seams");
            // ASSUMED fixture characterization, fixed before either drop: enough strength for
            // gentle support, lower work and strength on one seam than on its neighbour.
            seam.tensile = if internal == 0 { 1e5 } else { 1e9 };
            seam.bending = seam.tensile;
            seam.fracture_energy = if internal == 0 { 1.0 } else { 1e6 };
            joint.bond = Bond::Bonded(seam);
            internal += 1;
        }
    }
    assert_eq!(internal, 2, "the fixture is a chain, not a loop");
    (relaid(kind), ChunkGroup::new(group))
}

/// [`landing_slab`]'s group released tilted, its lowest corner 3 m over flat ground (fixture
/// placement), and run 3 s: the group, the live pieces then and the record.
fn drop_slab() -> (ChunkGroup, Vec<Piece>, Record) {
    let (kind, group) = landing_slab();
    let live = Live::new(&kind).group(&group);
    let rotation = Quat::from_rotation_x(0.25) * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let mut app = dropped(
        &geometry_fixture(&shipped_house()),
        (kind, live, &group),
        (rotation, 3.0, 0),
        &[],
    );
    let pieces = app
        .world_mut()
        .query::<&Piece>()
        .iter(app.world())
        .cloned()
        .collect();
    (group, pieces, app.world().resource::<Record>().clone())
}

/// `group` of the kind, `live` its state, released still and turned by `rotation`, its lowest
/// point `drop` m over the tallest of what lies under it, 30 m from the `placed` construction it
/// left, and run 3 s on the shipped sim with the crumble mounted and its landings logged: the app.
/// `phase` quarters of a step of that fall are done at the start, height and speed alike, so a
/// drop's phases bring one energy to four places in the step.
/// Under it lie flat ground and `blocks`, static boxes on that ground, each its middle (m, across
/// the ground from the group's own), its size (m) and its layer: `Terrain` is met as the ground,
/// another as rigid ([`crate::contact_law::Contactor::RIGID`]).
fn dropped(
    placed: &Arc<ConstructionKind>,
    (kind, live, group): (Arc<ConstructionKind>, Live, &ChunkGroup),
    (rotation, drop, phase): (Quat, f32, u8),
    blocks: &[(Vec2, Vec3, Layer)],
) -> App {
    let (mut app, construction) = composed_kind(false, placed);
    crate::debris::crumble::sim_plugin(&mut app);
    app.init_resource::<crate::debris::crumble::LandingLog>();
    let gravity = crate::physical_laws::gravity_mps2();
    app.insert_resource(Gravity(Vec3::NEG_Y * gravity));
    {
        let mut fixed = app
            .world_mut()
            .get_mut::<Breakage>(construction)
            .expect("the fixture's placed root");
        let state = &mut fixed.live;
        for &c in group {
            state.state.fate[c] = Fate::Fallen;
            state.swapped[usize::from(kind.layout.element_of[c])] = true;
        }
    }
    let (low, high) = group
        .iter()
        .flat_map(|&c| kind.layout.blocks[c].points.iter())
        .map(|p| rotation * *p)
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
            (low.min(p), high.max(p))
        });
    let middle = (low + high) / 2.0;
    let top = blocks.iter().map(|(_, size, _)| size.y).fold(0.0, f32::max);
    let speed = gravity * STEP * f32::from(phase) / 4.0;
    let height = top + drop - speed * speed / (2.0 * gravity) - low.y;
    let root = Transform::from_xyz(30.0 - middle.x, height, -middle.z).with_rotation(rotation);
    let launch = launch(&kind, &live, group, &[]);
    {
        let world = app.world_mut();
        let ground = (Vec2::ZERO, Vec3::new(40.0, 1.0, 40.0), -0.5, Layer::Terrain);
        let blocks = (blocks.iter()).map(|&(at, size, layer)| (at, size, size.y / 2.0, layer));
        for (at, size, height, layer) in std::iter::once(ground).chain(blocks) {
            world.spawn((
                RigidBody::Static,
                Position(Vec3::new(30.0 + at.x, height, at.y)),
                Collider::cuboid(size.x, size.y, size.z),
                CollisionLayers::new([layer], LayerMask::ALL),
            ));
        }
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        spawn_group(
            &mut commands,
            Departure {
                kind,
                group: group.clone(),
                root,
                live,
                tick: 0,
                construction: 3,
                launch,
            },
        );
        queue.apply(world);
        let mut falling = world.query_filtered::<&mut LinearVelocity, With<Piece>>();
        falling.single_mut(world).expect("one released piece").0 = Vec3::NEG_Y * speed;
    }
    for _ in 0..crate::sim_tick::seconds(3) {
        app.update();
    }
    assert!(app.world().get_entity(construction).is_ok());
    app
}

/// WHAT A FALLING MEMBER'S JOINTS TAKE IS WHAT ITS LANDING HANDS THEM, through the real solver and
/// the shipped landing: one member in five lengths, face down. Across its middle from 3 m it cracks
/// on a rigid block. On a hump of ground its joints store more than a crack costs and none cracks,
/// since the ground takes most of the contact: a limit of the law, which lacks a ledger of the
/// energy a loose piece still holds and so lets no strain pay
/// ([`crate::debris::crumble::Blow::strain`]). Flat from 4 m each length stops itself, so nothing
/// reaches the joints and none cracks, and on its two ends from 1 m none does, though either
/// landing could pay for a crack; and on its ends it presses with no more than its weight explains.
/// Tilted from 1 m, one end rests as the other slaps down, and what the resting end answers is no
/// press. A mutant that leaves half a blow in the press leaves ten weights there at the lowest
/// drop (DERIVED, `v / 2 g Δt`), and one that hands the joints the whole blow cracks the flat
/// landing.
///
/// Fixture: a wall of two boards 8 m by 0.4 m by 25 mm, each in five lengths, the upper one freed; the
/// blocks under it are a brick's size. What each landing brought is printed.
#[test]
fn a_member_cracks_where_its_landing_bends_it() {
    let (row, thin) = (Vec3::X, Vec3::Z);
    let length = 8.0;
    let kind = &crate::construction::tests::wall_construction(
        Vec3::new(length, 0.8, 0.025),
        [5, 2, 1],
        "Wood",
        schema::SurfaceFrame::Grain(row.to_array()),
    );
    let chunks = &kind.structure.chunks;
    let group = ChunkGroup::new((5..10).collect());
    // Its thinnest side up.
    let face_down = Quat::from_mat3(&Mat3::from_cols(row, thin, row.cross(thin)).transpose());
    let weight =
        group.iter().map(|&c| chunks[c].mass).sum::<f32>() * crate::physical_laws::gravity_mps2();

    let brick = Vec3::new(0.12, 0.07, 0.25);
    let end = Vec2::X * (length - brick.x) / 2.0;
    // Its landings, and how many bodies it ends in.
    let land = |name: &str, tilt: f32, drop: f32, blocks: &[(Vec2, Vec3, Layer)]| {
        let live = Live::new(kind).freed(&group);
        let mut app = dropped(
            kind,
            (kind.clone(), live, &group),
            (Quat::from_rotation_z(tilt) * face_down, drop, 0),
            blocks,
        );
        let world = app.world_mut();
        let pieces: Vec<Piece> = world.query::<&Piece>().iter(world).cloned().collect();
        assert!(
            (pieces.iter().flat_map(|piece| &piece.chunks))
                .all(|&c| group.binary_search(&usize::from(c)).is_ok()),
            "the wall it left stands: every landing logged is the member's"
        );
        let landings = world
            .resource::<crate::debris::crumble::LandingLog>()
            .0
            .clone();
        assert!(!landings.is_empty(), "{name}: it lands");
        for landed in &landings {
            let blow = &landed.blow;
            println!(
                "{name}, tick {}: press {:.3} weights, E_b {:.4} J, {} cracked for {:.1} J, contacts \
                 leave {:.1} J",
                landed.tick,
                pressed(blow) / weight,
                blow.strain,
                landed.crumble.cracked.len(),
                landed.crumble.spent,
                blow.energy,
            );
        }
        (landings, pieces.len())
    };
    let whole = |landings: &[crate::debris::crumble::Landed]| {
        landings
            .iter()
            .all(|landed| landed.crumble.cracked.is_empty())
    };

    let across = |layer| [(Vec2::ZERO, brick, layer)];
    let (middle, pieces) = land("middle from 3 m, rigid", 0.0, 3.0, &across(Layer::Vehicle));
    assert!(!whole(&middle) && pieces > 1, "it cracks across the brick");
    // Its sections are alike, so each crack costs the same.
    let price = (middle.iter().map(|landed| &landed.crumble))
        .filter(|crumble| !crumble.cracked.is_empty())
        .map(|crumble| crumble.spent / crumble.cracked.len() as f32)
        .fold(0.0, f32::max);
    let pays = |landings: &[crate::debris::crumble::Landed]| {
        landings.iter().any(|landed| landed.blow.energy > price)
    };

    let (hump, _) = land("middle from 3 m, ground", 0.0, 3.0, &across(Layer::Terrain));
    let short: Vec<_> = (hump.iter())
        .filter(|landed| landed.blow.energy < price)
        .collect();
    assert!(
        (short.iter()).any(|landed| landed.blow.strain > f64::from(price)),
        "premise: a landing whose joints store a crack's {price} J and whose contact leaves less"
    );
    assert!(
        (short.iter()).all(|landed| landed.crumble.cracked.is_empty()),
        "the contact's share cannot pay, and nothing else does"
    );

    let (flat, pieces) = land("flat from 4 m", 0.0, 4.0, &[]);
    assert!(pays(&flat), "premise: a crack costs {price} J");
    let fallen = f64::from(weight) * 4.0;
    let strain: f64 = flat.iter().map(|landed| landed.blow.strain).sum();
    assert!(
        strain <= 1e-2 * fallen,
        "a flat landing hands the joints {strain} J of the {fallen} J it fell with"
    );
    assert!(whole(&flat) && pieces == 1, "a flat landing cracks nothing");

    let ends = [end, -end].map(|at| (at, brick, Layer::Vehicle));
    let (ends, pieces) = land("two ends from 1 m", 0.0, 1.0, &ends);
    assert!(pays(&ends), "premise: a crack costs {price} J");
    for landed in &ends {
        // Its weight, and as much again for a step that ends inside the stop.
        let press = pressed(&landed.blow);
        assert!(
            press <= 2.0 * weight,
            "tick {}: it presses with {press} N, and weighs {weight} N",
            landed.tick
        );
    }
    assert!(whole(&ends) && pieces == 1, "a low drop cracks nothing");

    let (tilted, _) = land("tilted from 1 m", 0.1, 1.0, &[]);
    // DERIVED: a slap at `v` leaves `M v / 4` in the press where the resting end is no part of the
    // stop, some seven weights at the speed 1 m of fall gives; half of that is no load it holds.
    let leak = (2.0 * crate::physical_laws::gravity_mps2()).sqrt()
        / (4.0 * crate::physical_laws::gravity_mps2() * STEP);
    for landed in &tilted {
        let press = pressed(&landed.blow) / weight;
        assert!(
            press <= leak / 2.0,
            "tick {}: it presses with {press} weights",
            landed.tick
        );
    }
}

/// A LANDING'S CRACKS COST NO MORE THAN ITS CONTACT'S SHARE OF ITS STOP, whichever chunks the narrow
/// phase shows: the group's part of the work done at its contacts is all that pays
/// ([`crate::debris::crumble::Blow::energy`]), and that is no more than the chunk's compliance share
/// of the motion the fall gave it. A step can show a level panel on two chunks and leave the rest
/// just out of its reach, and the joints then read as stopping those: a mutant that lets that strain
/// pay breaks a panel wholly from a drop whose contact pays for a few cracks.
///
/// Fixture: the brick wall's panel, level, from low drops and a high one, each arriving at four
/// places in the step.
#[test]
fn a_landing_cracks_what_its_contact_pays_for() {
    use crate::contact_law::Contactor;
    let kind = crate::construction::tests::shipped_library()
        .get("wall_brick")
        .expect("the shipped brick wall");
    let chunks = &kind.structure.chunks;
    let group = (0..kind.layout.elements.len())
        .map(|e| {
            (kind.layout.chunks_of(e))
                .filter(|&c| {
                    kind.structure.footing(c) == Footing::Clear
                        && chunks[c].material.grained().is_none()
                })
                .collect::<Vec<_>>()
        })
        .max_by_key(Vec::len)
        .expect("a construction has elements");
    let group = ChunkGroup::new(group);
    let level = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let mass: f32 = group.iter().map(|&c| chunks[c].mass).sum();
    let ground = Contactor::ground().compliance;
    let share = (group.iter())
        .map(|&c| Contactor::chunk(&kind.structure, c).compliance)
        .map(|own| (own / (own + ground)) as f32)
        .fold(0.0, f32::max);
    let gravity = crate::physical_laws::gravity_mps2();
    let (mut strained, mut cracks) = (false, 0);
    for drop in [0.05_f32, 0.1, 0.2, 1.0] {
        // It meets the ground within a step of the fall's end, and that step adds its own speed.
        let speed = (2.0 * gravity * drop).sqrt() + 2.0 * gravity * STEP;
        let most = share * 0.5 * mass * speed * speed;
        for phase in 0..4 {
            let live = Live::new(kind).freed(&group);
            let app = dropped(
                kind,
                (kind.clone(), live, &group),
                (level, drop, phase),
                &[],
            );
            let log = app.world().resource::<crate::debris::crumble::LandingLog>();
            assert!(!log.0.is_empty(), "{drop} m, phase {phase}: it lands");
            for landed in &log.0 {
                let (blow, spent) = (&landed.blow, landed.crumble.spent);
                assert!(
                    spent <= blow.energy && blow.energy <= most,
                    "{drop} m, phase {phase}, tick {}: its cracks cost {spent} J, its contact left \
                     {} J of at most {most} J, its joints stored up to {} J",
                    landed.tick,
                    blow.energy,
                    blow.strain
                );
                strained |= blow.strain > f64::from(blow.energy);
                cracks += landed.crumble.cracked.len();
            }
        }
    }
    assert!(
        strained,
        "premise: a landing's strain could pay for more than its contact"
    );
    assert!(cracks > 0, "premise: some landing cracks");
}

/// The size of all a landing's presses, N.
fn pressed(blow: &crate::debris::crumble::Blow) -> f32 {
    blow.presses.iter().map(|touch| touch.force.length()).sum()
}

/// A RELEASED PART LANDS AND CRUMBLES INTO BODIES, end to end on the authority's shipped plugins
/// and real Avian contacts: the live bodies partition the part, more than one of them, and the
/// record writes none of its chunks as dust. A mutant that drops a fragment at the split, or
/// routes one out of simulation by its size, breaks it. Which fragments form is the law's (its
/// own tests); this witness asserts no count beyond a split.
#[test]
fn a_released_part_lands_and_crumbles_into_bodies() {
    let (group, pieces, record) = drop_slab();
    let mut owned: Vec<usize> = (pieces.iter())
        .flat_map(|piece| &piece.chunks)
        .map(|&c| usize::from(c))
        .collect();
    owned.sort_unstable();
    assert_eq!(owned, *group, "the bodies partition the released part");
    assert!(pieces.len() > 1, "the landing split the part");
    assert!(
        !(record.entries.iter()).any(|entry| matches!(entry.event, Event::Dust(_))),
        "a landing sends no matter to dust"
    );
}

/// A LOOSE GROUP STRUCK IN THE STEP THAT TAKES ITS PARTNER BELOW THE PLAY-AREA FLOOR LANDS AGAINST
/// THAT PARTNER, WHICH RETIRES AFTER THE LANDING (the game's environment destruction, game state
/// only), on the authority's shipped plugins and real Avian contacts. The landing law reads each
/// struck patch's far collider (`crumble::Contacts::other`) and holds a missing one a bug. A
/// mutant that retires before [`LandingSet`] panics there; one that never retires keeps the
/// partner. Fixture data: the speeds, the placement, the factor over the rest speed.
#[test]
fn a_group_struck_by_one_crossing_the_floor_lands_before_that_one_retires() {
    /// The crossing group's fall, m/s.
    const FALL: f32 = 2.0;
    /// The struck group closes on it at this many of its own rest speeds.
    const OVER_REST: f32 = 8.0;
    let kind = column_construction();
    let (mut app, placed) = composed_kind(false, &kind);
    crate::debris::crumble::sim_plugin(&mut app);
    // The groups are the placed construction's own.
    let construction = app.world().get::<Breakage>(placed).unwrap().construction;
    app.update(); // Bevy's first update has zero delta: no step.
    let floor = (app.world().resource::<crate::map::MapManifest>())
        .play_area
        .floor_m();
    let live = Live::new(&kind);
    let chunks = &live.structure.chunks;
    // By class: two chunks joined to each other and neither to the ground, the lower crossing.
    let grounded = |c: usize| {
        (live.structure.joints.iter()).any(|joint| joint.a == c && joint.b == Side::Ground)
    };
    let (crossing, struck) = (live.structure.joints.iter())
        .find_map(|joint| match joint.b {
            Side::Chunk(b) if !grounded(joint.a) && !grounded(b) => {
                Some(if chunks[joint.a].centroid.y < chunks[b].centroid.y {
                    (joint.a, b)
                } else {
                    (b, joint.a)
                })
            }
            _ => None,
        })
        .expect("the fixture joins two chunks clear of the ground");
    // Clear of the placed construction; the crossing group half a step's fall above the floor.
    let root = Transform::from_xyz(
        50.0,
        floor + 0.5 * FALL * STEP - chunks[crossing].centroid.y,
        0.0,
    );
    {
        let world = app.world_mut();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        for c in [crossing, struck] {
            let launch = launch(&kind, &live, &[c], &[]);
            spawn_piece(&mut commands, &kind, (construction, root), &[c], launch);
        }
        queue.apply(world);
    }
    let body = |app: &mut App, c: usize| {
        (app.world_mut().query::<(Entity, &Piece)>())
            .iter(app.world())
            .find_map(|(entity, piece)| (piece.chunks == [c as u16]).then_some(entity))
            .expect("each fixture chunk is one group")
    };
    let (crossing_body, struck_body) = (body(&mut app, crossing), body(&mut app, struck));
    let rest = app
        .world()
        .get::<SleepThreshold>(struck_body)
        .expect("a moving group's dynamic body carries its sleep threshold")
        .linear
        * app.world().resource::<PhysicsLengthUnit>().0;
    let fall = Vec3::NEG_Y * FALL;
    let onto = (chunks[crossing].centroid - chunks[struck].centroid).normalize();
    (app.world_mut().entity_mut(crossing_body)).insert(LinearVelocity(fall));
    (app.world_mut().entity_mut(struck_body))
        .insert(LinearVelocity(fall + onto * OVER_REST * rest));
    app.update();
    let pair = [crossing_body, struck_body];
    assert!(
        (app.world().resource::<ContactTransfers>())
            .groups()
            .flatten()
            .any(|point| {
                ([point.reference, point.other] == pair || [point.other, point.reference] == pair)
                    && point.closing_speed > rest
                    && point.impulse.dot(point.normal) != 0.0
            }),
        "the step struck the staying group against the crossing one"
    );
    assert!(
        app.world().get_entity(struck_body).is_ok(),
        "the struck group stays"
    );
    assert!(
        app.world().get_entity(crossing_body).is_err(),
        "the crossing group retired in the step it crossed"
    );
    assert!(
        (app.world().resource::<Record>().entries.iter())
            .any(|entry| entry.event == Event::Dust(crossing as u16)),
        "its chunk is recorded as dust"
    );
}

/// Splitting preserves the occupied collider mass, linear momentum, angular momentum and
/// kinetic energy of the parent's rigid velocity field. No split may manufacture a launch.
#[test]
fn split_children_inherit_the_parents_rigid_momentum() {
    use bevy::ecs::system::RunSystemOnce;
    let (mut app, _) = composed(false);
    let (kind, group) = landing_slab();
    let root = Transform::from_xyz(30.0, 20.0, 0.0).with_rotation(Quat::from_rotation_y(0.7));
    let live = Live::new(&kind).group(&group);
    let parent = launch(&kind, &live, &group, &[]);
    let centre = root.translation + root.rotation * parent.centre;
    let velocity = Vec3::new(2.0, -3.0, 1.0);
    let spin = Vec3::new(0.3, 0.5, -0.2);
    let inertia = Mat3::from_quat(root.rotation)
        * parent.mass_properties.angular_inertia_tensor().to_mat3()
        * Mat3::from_quat(root.rotation).transpose();
    let energy = 0.5 * parent.mass_properties.mass * velocity.length_squared()
        + 0.5 * spin.dot(inertia * spin);
    let total_mass = parent.mass_properties.mass;
    let momentum = parent.mass_properties.mass * velocity;
    let angular = inertia * spin;
    let children = [group[..1].to_vec(), group[1..].to_vec()]
        .into_iter()
        .map(ChunkGroup::new)
        .map(|part| {
            let child = live.group(&part);
            (part, child)
        })
        .collect();
    {
        let world = app.world_mut();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        spawn_group(
            &mut commands,
            Departure {
                kind: kind.clone(),
                root,
                group,
                live,
                tick: 0,
                construction: 3,
                launch: parent,
            },
        );
        queue.apply(world);
    }
    let entity = app
        .world_mut()
        .query_filtered::<Entity, With<Piece>>()
        .single(app.world())
        .unwrap();
    // The group's exact COM offset is obtained synchronously from its data-built colliders.
    let breakage = app.world().get::<Breakage>(entity).unwrap();
    let exact = launch(
        &kind,
        &breakage.live,
        &app.world()
            .get::<Piece>(entity)
            .unwrap()
            .chunks
            .iter()
            .map(|&c| usize::from(c))
            .collect::<Vec<_>>(),
        &[],
    );
    let offset = exact.centre - exact.centroid;
    app.world_mut().entity_mut(entity).insert((
        LinearVelocity(velocity),
        AngularVelocity(spin),
        ComputedCenterOfMass(offset),
        PendingSplit { children, tick: 1 },
    ));
    app.world_mut().run_system_once(split_groups).unwrap();
    let mut sum_mass = 0.0;
    let (mut sum_p, mut sum_l, mut sum_e) = (Vec3::ZERO, Vec3::ZERO, 0.0);
    let world = app.world_mut();
    for (piece, pose, rotation, velocity, spin, breakage) in world
        .query::<(
            &Piece,
            &Position,
            &Rotation,
            &LinearVelocity,
            &AngularVelocity,
            &Breakage,
        )>()
        .iter(world)
    {
        let group: Vec<_> = piece.chunks.iter().map(|&c| usize::from(c)).collect();
        let geometry = launch(&kind, &breakage.live, &group, &[]);
        let r = Mat3::from_quat(rotation.0);
        let inertia =
            r * geometry.mass_properties.angular_inertia_tensor().to_mat3() * r.transpose();
        let at = pose.0 + rotation.0 * (geometry.centre - geometry.centroid);
        sum_mass += geometry.mass_properties.mass;
        sum_p += geometry.mass_properties.mass * velocity.0;
        sum_l += inertia * spin.0 + (at - centre).cross(geometry.mass_properties.mass * velocity.0);
        sum_e += 0.5 * geometry.mass_properties.mass * velocity.0.length_squared()
            + 0.5 * spin.0.dot(inertia * spin.0);
    }
    assert!((sum_p - momentum).length() <= 1e-4 * momentum.length());
    // Resolution: each child's lever `at − centre` is a difference of f32 positions near the root,
    // each off by up to an ulp of the root's distance (DERIVED), times the momentum it carries.
    let levers = 2.0 * f32::EPSILON * root.translation.length() * momentum.length();
    assert!((sum_l - angular).length() <= 1e-4 * angular.length() + levers);
    assert!((sum_e - energy).abs() <= 1e-4 * energy);
    assert!((sum_mass - total_mass).abs() < 1e-5 * total_mass);
}

/// A moving group holds only its own chunks: an unbreakable element stays with the placed
/// construction, so a ray through where it stood, in a group's construction frame, meets nothing
/// there. A blast or field ray stopped by it would shade the group's real neighbours. ASSUMED
/// fixture: one shipped element relabelled unbreakable, a group that owns no chunk on the ray.
#[test]
fn an_unbreakable_element_blocks_only_its_placed_construction() {
    let kind = shipped_house();
    let (e, _) = fixture_chunks(&kind);
    let mut layout = kind.layout.clone();
    layout.elements[e] = None;
    let block = &layout.element_blocks[e];
    let centre = block.points.iter().copied().sum::<Vec3>() / block.points.len() as f32;
    let origin = centre + Vec3::Y * 100.0;
    let mut shape = Shape::intact(&layout);
    shape.fate.fill(Fate::Dust);
    assert!(matches!(
        first_chunk(&layout, &shape, true, origin, Vec3::NEG_Y),
        Some((None, _))
    ));
    assert_eq!(
        first_chunk(&layout, &shape, false, origin, Vec3::NEG_Y),
        None
    );
}

/// A moving group's field blows reach its body only where their chunk still stands after the
/// laws: a blow on a chunk it turned to dust went into crushing it, as on a standing construction,
/// and must not reach the parent velocity its split children inherit. ASSUMED fixture loads.
#[test]
fn a_field_blow_on_a_dusted_chunk_moves_no_moving_group() {
    let kind = shipped_house();
    let (_, [a, b, _]) = fixture_chunks(&kind);
    let live = Live::new(&kind);
    let mut state = live.state.clone();
    state.fate[a] = Fate::Dust;
    let blow = |chunk: usize| Load {
        chunk,
        at: live.structure.chunks[chunk].centroid,
        energy: 1.0,
        crushed: 0.0,
        blow: Vec3::X,
        press: Vec3::ZERO,
        peak: None,
        origin: Origin::Field,
    };
    let loads = [blow(a), blow(b)];
    let moved: Vec<usize> = field_blows(&loads, &state).map(|load| load.chunk).collect();
    assert_eq!(moved, vec![b]);
}

/// A WALL CRUSHES WITH THE ENERGY A CONE CARRIES (the game's environment destruction model, game
/// state only). The production shell reader queues each of a cone's directions at `S / N` joules,
/// so a chunk every direction stops on crushes the energy the cone carries, its round's lost
/// energy times the exit's strength ratio ([`crate::ballistics::spall_cone::field_strength`]),
/// over the chunk's crushing energy density: no HP unit, the cone's or the line's, enters it. A
/// reader that converts a ray's joules through a unit, or drops the `1 / N` share, fails here.
/// Who relies on it: every construction a spall cone meets. Fixture data: 2.7 MJ carried at a ratio
/// of 1, `λ` 2, 64 directions, all stopping on one law chunk of the shipped house.
#[test]
fn a_wall_crushes_with_the_energy_a_cone_carries() {
    use crate::ballistics::spall_cone::{ConeShape, FieldDescriptor, field_strength};
    use crate::ballistics::{SpallCone, SpallRay};
    let kind = shipped_house();
    let structure = kind.layout.structure(&kind.asset);
    let (_, [c, ..]) = fixture_chunks(&kind);
    let crush = structure.chunks[c].material.crush;
    let carried = 2_700_000.0_f32; // Fixture data: J.
    let strength = field_strength(carried);
    let spread = ConeShape::new(64)
        .unwrap()
        .spread(FieldDescriptor::ball(2.0))
        .unwrap();
    let rays = spread
        .directions(Dir3::NEG_Z)
        .map(|(direction, f)| SpallRay {
            direction,
            end: Vec3::ZERO,
            strength: strength * f,
            doses: Vec::new(),
        })
        .collect();
    let cone = SpallCone {
        inside: None,
        origin: Vec3::ZERO,
        axis: Dir3::NEG_Z,
        field: spread.field(),
        strength,
        in_contact: false,
        rays,
    };
    let (mut app, _) = composed(false);
    let shell = app
        .world_mut()
        .spawn((
            PenetrationMarks::default(),
            SpallMarks {
                cones: vec![cone],
                ..default()
            },
        ))
        .id();
    app.world_mut().trigger(ShellMarched {
        shell,
        marks_from: 0,
        cones_from: 0,
        lines: Vec::new(),
        burst: None,
    });
    let queue = app.world().resource::<Queue>();
    let hits: Vec<_> = queue.0[0]
        .rays
        .iter()
        .map(|ray| (c, ray.end, ray.energy, ray.blow))
        .collect();
    let crushed: f64 = fracture::Load::field(&hits, |_| crush)
        .iter()
        .map(|load| f64::from(load.crushed))
        .sum();
    let want = f64::from(carried) / f64::from(crush);
    assert!(
        (crushed - want).abs() <= 1e-6 * want,
        "crushed {crushed} m³ against {want} m³ for {carried} J at {crush} J/m³"
    );
}

/// A shipped house whose fixture element `e` is two chunks stacked along +Z, `front` over z 0–1 m
/// and `rear` over z 1–2 m, each 4 m by 2 m about the Z axis; every other chunk of it lies far off.
/// Fixture crush energy resolves channels above the record's millimetre quantum.
fn stacked_chunks() -> (App, Entity, ConstructionKind, usize, [usize; 2]) {
    let (app, root) = composed(false);
    let mut kind = (*shipped_house()).clone();
    let (e, [front, rear, _]) = fixture_chunks(&kind);
    for c in kind.layout.chunks_of(e) {
        kind.layout.blocks[c] = Block::cuboid(Vec3::splat(100.0), Vec3::splat(101.0));
    }
    kind.layout.blocks[front] = Block::cuboid(Vec3::new(-2.0, -1.0, 0.0), Vec3::new(2.0, 1.0, 1.0));
    kind.layout.blocks[rear] = Block::cuboid(Vec3::new(-2.0, -1.0, 1.0), Vec3::new(2.0, 1.0, 2.0));
    kind.layout.materials[front].crush = 1000.0;
    kind.layout.materials[rear].crush = 1000.0;
    (app, root, kind, e, [front, rear])
}

/// What the shipped shell observer and [`take_lines`] make of a line through element `e` of `kind`,
/// from `a` to `b` in `root`'s frame turned by `rotation`, spending the fixture's 7 J of which 5 J
/// at entry, and delivering `transit` N·s along it and `entry_blow` N·s at entry. `None` when no
/// chunk took the line.
fn marched_line(
    app: &mut App,
    root: Entity,
    kind: &ConstructionKind,
    e: usize,
    rotation: Quat,
    (a, b): (Vec3, Vec3),
    (transit, entry_blow): (Vec3, Vec3),
) -> Option<Taken> {
    use crate::ballistics::{DeliveredLine, VolumeCrossing};
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut().get_mut::<Breakage>(root).unwrap().kind = Arc::new(kind.clone());
    app.world_mut()
        .entity_mut(root)
        .insert((Position(Vec3::ZERO), Rotation(rotation)));
    let volume = app
        .world_mut()
        .query::<(Entity, &Element, &ChildOf)>()
        .iter(app.world())
        .find(|(_, index, parent)| usize::from(index.0) == e && parent.parent() == root)
        .map(|(entity, ..)| entity)
        .unwrap();
    let shell = app.world_mut().spawn(PenetrationMarks::default()).id();
    app.world_mut().trigger(ShellMarched {
        shell,
        marks_from: 0,
        cones_from: 0,
        burst: None,
        lines: vec![DeliveredLine {
            // Fixture disc: only exposed rays enter the delivered record.
            contacts: [-0.08, 0.0, 0.08]
                .into_iter()
                .filter_map(|x| {
                    let (from, to) = (a + Vec3::X * x, b + Vec3::X * x);
                    kind.layout
                        .chunks_of(e)
                        .any(|c| {
                            kind.layout.blocks[c]
                                .span(from, (to - from).normalize())
                                .is_some_and(|(lo, hi)| hi.min(from.distance(to)) > lo.max(0.0))
                        })
                        .then_some((rotation * from, rotation * to))
                })
                .collect(),
            crossing: VolumeCrossing {
                volume,
                entry: rotation * a,
                end: rotation * b,
                chord: a.distance(b),
                cost: 0.0,
                energy: 7.0,
                perforated: true,
            },
            momentum: rotation * (entry_blow + transit),
            entrance_momentum: rotation * entry_blow,
            entrance_energy: 5.0,
        }],
    });
    app.world_mut()
        .run_system_once(move |p: DepositParam| {
            let deposit = p
                .queue
                .0
                .last()
                .expect("the shipped shell observer queues its line");
            let mut taken = BTreeMap::new();
            take_lines(ComputeTaskPool::get(), &p, deposit, &mut taken);
            taken.remove(&root)
        })
        .unwrap()
}

/// The game's damage model delivers a point exchange to the contacted construction chunk.
/// Bounce consumers rely on no invented chord or dropped work. Fixture: the stacked element's
/// front face receives the helper's point work and impulse, with no transit momentum.
#[test]
fn a_point_exchange_reaches_the_chunk_at_its_contact() {
    let (mut app, root, kind, e, [front, _]) = stacked_chunks();
    let blow = Vec3::X * 2.0;
    let taken = marched_line(
        &mut app,
        root,
        &kind,
        e,
        Quat::IDENTITY,
        (Vec3::ZERO, Vec3::ZERO),
        (Vec3::ZERO, blow),
    )
    .unwrap();
    assert!(
        taken
            .line_loads
            .iter()
            .all(|load| load.chunk == front && load.at == Vec3::ZERO)
    );
    assert!((taken.line_loads.iter().map(|load| load.blow).sum::<Vec3>() - blow).length() < 1e-6);
    assert_eq!(
        taken.line_loads.iter().map(|load| load.energy).sum::<f32>(),
        7.0
    );
}

/// The game's damage model reports a crossing on the disc's axis, so a disc whose rim alone bit an
/// intact element has an axis clear of every chunk. Destruction relies on that line's whole work
/// and momentum wearing the chunk the rim met. Fixture: the axis runs 30 mm clear of one side, past each chunk.
#[test]
fn a_line_only_the_rim_met_wears_the_contacted_chunk() {
    for (near, z) in [(0, 0.1..0.6), (1, 1.4..1.9)] {
        let (mut app, root, kind, e, chunks) = stacked_chunks();
        let (a, b) = (Vec3::new(2.03, 0.0, z.start), Vec3::new(2.03, 0.0, z.end));
        let (transit, entry_blow) = (Vec3::Z * 30.0, Vec3::X * 12.0);
        let taken = marched_line(
            &mut app,
            root,
            &kind,
            e,
            Quat::from_rotation_y(0.7),
            (a, b),
            (transit, entry_blow),
        )
        .expect("the element's chunk takes the rim's line");
        let &[(c, from, to, energy)] = taken.lines.as_slice() else {
            panic!("one chunk takes the whole line: {:?}", taken.lines);
        };
        assert_eq!(c, chunks[near]);
        assert_eq!(energy, 7.0);
        assert!(from.distance(a) < 1e-4 && to.distance(b) < 1e-4);
        assert!(taken.line_loads.iter().all(|load| load.chunk == c));
        let total: Vec3 = taken.line_loads.iter().map(|load| load.blow).sum();
        assert!((total - transit - entry_blow).length() < 1e-4);
        let work: f32 = taken.line_loads.iter().map(|load| load.energy).sum();
        assert!((work - 7.0).abs() < 1e-5);
    }
}

/// The game's damage model allocates a disc's work and momentum over every chunk it met.
/// Fixture: equal-depth chunks and a disc straddling their side; crossing that side with the
/// axis must preserve the split, which the destruction laws rely on for continuous wear.
#[test]
fn a_rim_crossing_shares_the_work_across_the_chunks_it_met() {
    for x in [1.97, 1.9999, 2.0001, 2.03] {
        let (mut app, root, kind, e, [front, rear]) = stacked_chunks();
        let taken = marched_line(
            &mut app,
            root,
            &kind,
            e,
            Quat::IDENTITY,
            (Vec3::new(x, 0.0, 0.1), Vec3::new(x, 0.0, 1.9)),
            (Vec3::Z * 30.0, Vec3::X * 12.0),
        )
        .unwrap();
        let work = |c| {
            taken
                .line_loads
                .iter()
                .filter(|load| load.chunk == c)
                .map(|load| load.energy)
                .sum::<f32>()
        };
        let blow = |c| {
            taken
                .line_loads
                .iter()
                .filter(|load| load.chunk == c)
                .map(|load| load.blow)
                .sum::<Vec3>()
        };
        assert!(
            (work(front) - 6.0).abs() < 1e-4,
            "axis {x}: front {} J",
            work(front)
        );
        assert!(
            (work(rear) - 1.0).abs() < 1e-4,
            "axis {x}: rear {} J",
            work(rear)
        );
        assert!((blow(front) - Vec3::Z * 15.0 - Vec3::X * 12.0).length() < 1e-4);
        assert!((blow(rear) - Vec3::Z * 15.0).length() < 1e-4);
    }
}

/// The game's damage model: a skid does all its work at the face, so its line has no chord and
/// names no chunk. Destruction relies on the chunk at its point taking the work and blow whole,
/// with no panic on the authority's per-round path.
#[test]
fn a_skids_line_with_no_chord_wears_the_chunk_at_its_point() {
    for (near, z) in [(0, 0.1), (1, 1.9)] {
        let (mut app, root, kind, e, chunks) = stacked_chunks();
        let at = Vec3::new(1.9, 0.0, z);
        let entry_blow = Vec3::X * 12.0;
        let taken = marched_line(
            &mut app,
            root,
            &kind,
            e,
            Quat::IDENTITY,
            (at, at),
            (Vec3::ZERO, entry_blow),
        )
        .expect("the chunk at the skid's point takes its line");
        assert!(
            taken
                .line_loads
                .iter()
                .all(|load| load.chunk == chunks[near]),
            "{:?}",
            taken.line_loads
        );
        let total: Vec3 = taken.line_loads.iter().map(|load| load.blow).sum();
        assert!((total - entry_blow).length() < 1e-4);
        let work: f32 = taken.line_loads.iter().map(|load| load.energy).sum();
        assert!((work - 7.0).abs() < 1e-5);
    }
}

/// The game's damage model preserves work when world rounding collapses a resolved axis.
/// Construction reads a surviving sample chord first; only a point without one uses its location.
/// Fixture: at z = 1000 m, the 1000.00001 m stop rounds to entry, beside a lateral chunk seam.
#[test]
fn a_far_collapsed_axis_reads_surviving_contacts_before_its_point() {
    use crate::ballistics::{DeliveredLine, VolumeCrossing};
    use bevy::ecs::system::RunSystemOnce;
    for contacted in [false, true] {
        let (mut app, root, mut kind, e, [left, right]) = stacked_chunks();
        kind.layout.blocks[left] =
            Block::cuboid(Vec3::new(-2.0, -1.0, 0.0), Vec3::new(0.0, 1.0, 1.0));
        kind.layout.blocks[right] =
            Block::cuboid(Vec3::new(0.0, -1.0, 0.0), Vec3::new(2.0, 1.0, 1.0));
        app.world_mut().get_mut::<Breakage>(root).unwrap().kind = Arc::new(kind.clone());
        let volume = app
            .world_mut()
            .query::<(Entity, &Element, &ChildOf)>()
            .iter(app.world())
            .find(|(_, index, parent)| usize::from(index.0) == e && parent.parent() == root)
            .map(|(entity, ..)| entity)
            .unwrap();
        let entry = Vec3::new(0.02, 0.0, 1000.0);
        let end = Vec3::new(0.02, 0.0, 1000.00001_f64 as f32);
        assert_eq!(
            entry, end,
            "fixture must lose the resolved axis chord to world rounding"
        );
        let contacts = if contacted {
            vec![(
                Vec3::new(-0.02, 0.0, 1000.0),
                Vec3::new(-0.02, 0.0, 1000.05),
            )]
        } else {
            vec![(entry, end)]
        };
        let blow = Vec3::Z * 30.0 + Vec3::X * 12.0;
        let deposit = RawDeposit {
            crossings: vec![DeliveredLine {
                crossing: VolumeCrossing {
                    volume,
                    entry,
                    end,
                    chord: 0.00001,
                    cost: 0.0,
                    energy: 7.0,
                    perforated: false,
                },
                contacts,
                momentum: blow,
                entrance_energy: 5.0,
                entrance_momentum: Vec3::X * 12.0,
            }],
            ..default()
        };
        app.world_mut()
            .entity_mut(root)
            .insert((Position(Vec3::Z * 1000.0), Rotation::IDENTITY));
        let taken = app
            .world_mut()
            .run_system_once(move |p: DepositParam| {
                let mut taken = BTreeMap::new();
                take_lines(ComputeTaskPool::get(), &p, &deposit, &mut taken);
                taken
                    .remove(&root)
                    .expect("a collapsed line retains its exchange")
            })
            .unwrap();
        let owner = if contacted { left } else { right };
        assert!(
            taken.line_loads.iter().all(|load| load.chunk == owner),
            "contacted {contacted}: {:?}",
            taken.line_loads
        );
        assert!((taken.line_loads.iter().map(|load| load.energy).sum::<f32>() - 7.0).abs() < 1e-5);
        assert!(
            (taken.line_loads.iter().map(|load| load.blow).sum::<Vec3>() - blow).length() < 1e-4
        );
    }
}

/// An element that never breaks owns no chunk ([`Layout::chunks_of`]) and still has its collider,
/// so a round crossing it is routine. Destruction relies on that line wearing nothing and ending
/// no session: a mutant that restores the allocation panic fails here.
#[test]
fn a_line_through_an_element_that_never_breaks_wears_nothing() {
    let (mut app, root, mut kind, e, _) = stacked_chunks();
    kind.layout.elements[e] = None;
    let taken = marched_line(
        &mut app,
        root,
        &kind,
        e,
        Quat::IDENTITY,
        (Vec3::new(0.0, 0.0, -0.1), Vec3::new(0.0, 0.0, 2.1)),
        (Vec3::Z * 30.0, Vec3::X * 12.0),
    );
    assert!(taken.is_none());
}

/// The game's damage model sends a nonzero line through the shipped message reader and chunk
/// allocator. Destruction relies on the carrier staying at entry and the core following its chord.
/// Fixture: equal-depth front and rear chunks, head-on and oblique paths, rotated in world;
/// 5 J stop at entry and the core's 2 J divide equally. Momentum has its own independent budget.
#[test]
fn a_marched_line_keeps_carrier_work_and_bend_at_entry() {
    for slope in [0.0, 0.4] {
        let (mut app, root, kind, e, [front, rear]) = stacked_chunks();
        let a = Vec3::new(-0.1 * slope, 0.0, -0.1);
        let b = Vec3::new(2.1 * slope, 0.0, 2.1);
        let dir = (b - a).normalize();
        let entry_axis = dir
            .cross(if dir.x.abs() < 0.9 { Vec3::X } else { Vec3::Y })
            .normalize();
        let entry_blow = entry_axis * 12.0;
        let transit_blow = dir * 30.0;
        let taken = marched_line(
            &mut app,
            root,
            &kind,
            e,
            Quat::from_rotation_y(0.7),
            (a, b),
            (transit_blow, entry_blow),
        )
        .unwrap();
        assert_eq!(
            taken
                .lines
                .iter()
                .map(|line| line.0)
                .collect::<std::collections::BTreeSet<_>>(),
            std::collections::BTreeSet::from([front, rear])
        );
        let holes = holes_of(&kind, &taken.lines, &[]);
        assert_eq!(holes.len(), 2, "both crossed chunks keep a visual channel");
        for &(c, from, to, _) in &taken.lines {
            let energy = if c == front { 6.0 } else { 1.0 };
            let volume = energy / kind.layout.materials[c].crush;
            let radius = (volume / (std::f32::consts::PI * from.distance(to)))
                .sqrt()
                .min((0.75 * volume / std::f32::consts::PI).cbrt());
            let hole = holes.iter().find(|(chunk, _)| *chunk == c).unwrap().1;
            assert_eq!(
                hole.radius,
                (radius * 1000.0).round() as u16,
                "the game's damage-model view must include the entrance work in its first chunk's hole"
            );
        }
        let loads = taken.line_loads;
        let total: Vec3 = loads.iter().map(|load| load.blow).sum();
        assert!((total - entry_blow - transit_blow).length() < 1e-4);
        assert!((loads.iter().map(|load| f64::from(load.energy)).sum::<f64>() - 7.0).abs() < 1e-5);
        let first_chunk = loads
            .iter()
            .min_by(|a, b| a.at.dot(dir).total_cmp(&b.at.dot(dir)))
            .unwrap()
            .chunk;
        let mut chunks = BTreeMap::<usize, Vec3>::new();
        let mut energies = BTreeMap::<usize, f32>::new();
        for load in loads {
            *energies.entry(load.chunk).or_default() += load.energy;
            *chunks.entry(load.chunk).or_default() += load.blow;
        }
        assert!(
            chunks.len() > 1,
            "the fixture exercises allocation across chunks"
        );
        for (chunk, energy) in energies {
            let expected = if chunk == first_chunk { 6.0 } else { 1.0 };
            assert!(
                (energy - expected).abs() < 1e-4,
                "slope {slope}, chunk {chunk}: retained {energy} J, expected {expected} J"
            );
        }
        for (chunk, blow) in chunks {
            let bend = blow.dot(entry_axis);
            assert!((bend - if chunk == first_chunk { 12.0 } else { 0.0 }).abs() < 1e-4);
        }
    }
}

/// Fixture: the surrounding geometry is held by high cohesive strength in both modes.
/// These probes challenge collider hand-off and contact energy, independently of structural
/// failure elsewhere in the construction. Density, geometry and stiffness remain the asset's.
fn geometry_fixture(kind: &Arc<ConstructionKind>) -> Arc<ConstructionKind> {
    let seam = fracture::Seam {
        fixing: None,
        tensile: 1e12,
        bending: 1e12,
        fracture_energy: 1e12,
        shear: fracture::Shear {
            cohesion: 1e12,
            energy: 1e12,
        },
    };
    seamed(kind, seam)
}

/// `group` freed where it stood in a composed house `offset` from the origin, its neighbours still
/// standing and gravity on (fixture 9.81 m/s²): the app, and the body the launch expects, as mass,
/// inertia and centre about the collider frame.
fn freed_in_place(group: &[usize], offset: Vec3) -> (App, (f32, Mat3, Vec3)) {
    let group = &ChunkGroup::new(group.to_vec());
    let kind = geometry_fixture(&shipped_house());
    let (mut app, root) = composed_kind(false, &kind);
    app.insert_resource(Gravity(Vec3::NEG_Y * 9.81));
    app.world_mut()
        .get_mut::<Transform>(root)
        .unwrap()
        .translation = offset;
    for _ in 0..2 {
        app.update();
    }
    let live = {
        let mut fixed = app.world_mut().get_mut::<Breakage>(root).unwrap();
        let live = &mut fixed.live;
        for &c in group {
            live.state.fate[c] = Fate::Fallen;
            live.swapped[usize::from(kind.layout.element_of[c])] = true;
        }
        live.clone()
    };
    for _ in 0..2 {
        app.update();
    }
    let piece_live = live.group(group);
    let launched = launch(&kind, &piece_live, group, &[]);
    let body = (
        launched.mass_properties.mass,
        launched.mass_properties.angular_inertia_tensor().to_mat3(),
        launched.centre - launched.centroid,
    );
    let world = app.world_mut();
    let mut queue = bevy::ecs::world::CommandQueue::default();
    let mut commands = Commands::new(&mut queue, world);
    spawn_group(
        &mut commands,
        Departure {
            kind,
            group: group.clone(),
            root: Transform::from_translation(offset),
            live: piece_live,
            tick: 0,
            construction: 3,
            launch: launched,
        },
    );
    queue.apply(world);
    (app, body)
}

/// A FREED CHUNK MOVES AS THE MATERIAL IT OCCUPIES (the game's environment destruction model). The
/// launch holds the mass the structure's weight law carried, and the spawned body holds the
/// launch's mass, inertia and centre, so a blow leaves the velocity its load computed.
/// The two chunks are fixture data.
#[test]
fn a_freed_chunk_moves_as_the_material_it_occupies() {
    let kind = shipped_house();
    // On level ground, a footed chunk's part's mass as its occupied hull holds it.
    let live = Live::new(&kind);
    for c in 0..kind.layout.chunks.len() {
        let mass = launch(&kind, &live, &[c], &[]).mass_properties.mass;
        let ratio = mass / live.structure.chunks[c].mass;
        assert!(
            (ratio - 1.0).abs() < 1e-3,
            "chunk {c}: launch/structure mass {ratio}"
        );
    }
    let (_, [c, other, _]) = fixture_chunks(&kind);
    let (mut app, (mass, inertia, centre)) =
        freed_in_place(&[c.min(other), c.max(other)], Vec3::ZERO);
    app.update();
    let mut bodies = app.world_mut().query_filtered::<(
        &ComputedMass,
        &ComputedAngularInertia,
        &ComputedCenterOfMass,
    ), With<Piece>>();
    let (body_mass, body_inertia, body_centre) = bodies.single(app.world()).unwrap();
    // Resolution: relative 1e-5 exceeds f32 aggregation error but catches a unit-density solid
    // accidentally contributing mass beside the occupied contact properties.
    assert!((body_mass.value() / mass - 1.0).abs() < 1e-5);
    let largest = |m: Mat3| {
        m.to_cols_array()
            .map(f32::abs)
            .into_iter()
            .fold(0.0, f32::max)
    };
    assert!(largest(body_inertia.tensor().to_mat3() - inertia) < 1e-3 * largest(inertia));
    assert!((body_centre.0 - centre).length() < 1e-3);
}

/// A CHUNK FREED IN PLACE TAKES NO ENERGY FROM ITS NEIGHBOURS (the game's environment destruction
/// model). It touched them standing, so the first contact must not resolve that touch as a blow:
/// kinetic energy stays under gravity's work on it, tick by tick, at the origin and where f32
/// rounding of a position is coarse. Contact on the whole hull fails: MEASURED +0.22 J/kg and a
/// 5.5 cm kick. Fixture: the middle chunk of at most eight sampled breakable elements.
#[test]
fn a_chunk_freed_in_place_takes_no_energy_from_its_neighbours() {
    let kind = shipped_house();
    let layout = &kind.layout;
    let structure = &kind.structure;
    let elements: Vec<usize> = (0..layout.elements.len())
        .filter(|&e| !layout.chunks_of(e).is_empty())
        .collect();
    for e in elements.iter().step_by(elements.len().div_ceil(8)) {
        let chunks = layout.chunks_of(*e);
        let c = chunks.start + chunks.len() / 2;
        // The fixture writes fates without parting joints, and a group's constructor refuses a
        // member the ground holds (`Live::group`): a buried chunk, or a footed one on its foot.
        if structure.footing(c) != fracture::Footing::Clear {
            continue;
        }
        for offset in [Vec3::ZERO, Vec3::splat(1000.0)] {
            let (mut app, (mass, inertia, _)) = freed_in_place(&[c], offset);
            let start_height = offset.y + structure.chunks[c].centroid.y;
            for tick in 0..crate::sim_tick::seconds(2) {
                app.update();
                let mut bodies = app.world_mut().query_filtered::<(
                    &Position,
                    &Rotation,
                    &LinearVelocity,
                    &AngularVelocity,
                ), With<Piece>>();
                let (at, turn, velocity, spin) = bodies
                    .single(app.world())
                    .unwrap_or_else(|e| panic!("chunk {c} at {offset}, tick {tick}: {e}"));
                let turn = Mat3::from_quat(turn.0);
                let kinetic = 0.5 * mass * velocity.0.length_squared()
                    + 0.5 * spin.0.dot(turn * inertia * turn.transpose() * spin.0);
                // The height's own f32 rounding bounds how well gravity's work is known.
                let rounding = f32::EPSILON * start_height.abs().max(1.0);
                let work = mass * 9.81 * (start_height - at.0.y + rounding);
                assert!(
                    kinetic <= work,
                    "chunk {c} at {offset}, tick {tick}: {kinetic} J from {work} J of gravity"
                );
            }
        }
    }
}

/// The game's environment destruction separates contact only where two bodies' coplanar faces
/// meet. On every shipped kind and on a site's footed parts, read from the joints' own geometry
/// rather than the code that picks faces: each contact hull is its chunk's half-spaces with the
/// faces at its joints set back `LOOSE_GAP_M`, a seam foot's on its part's cut, so two chunks
/// freed in place stand at least twice that apart, and no other face moves. Fixture: the footed
/// wall ([`crate::construction::tests::footed_wall`]), whose parts' joints all lie over the ground
/// but those under the cut. A mutant that sets back a face opposite its joint leaves the joint
/// flush and fails; a proportional inset moves farther faces by more and fails.
#[test]
fn contact_hulls_set_back_only_joint_faces_by_the_contact_gap() {
    for kind in shipped_kinds() {
        // The kind's hulls are its chunks' whole, as baked.
        let structure = &kind.layout.structure(&kind.asset);
        for (c, block) in kind.layout.blocks.iter().enumerate() {
            let centroid = structure.chunks[c].centroid;
            set_back_at_joints(
                c,
                block,
                centroid,
                structure.joints.iter(),
                kind.hulls.contact(c),
            );
        }
    }
    let (kind, grid, pose) = crate::construction::tests::footed_wall();
    let live = Breakage::sited(kind.clone(), 0, Site::Terrain(&grid, pose))
        .expect(FIXTURE_FOOTS)
        .live;
    let structure = &live.structure;
    let mut parts = 0;
    for c in 0..structure.chunks.len() {
        let Footing::Footed(slot) = structure.footing(c) else {
            continue; // A clear or buried chunk keeps its kind's hulls.
        };
        let block = structure.block(c, &kind.layout.blocks);
        let hull = live.parts.contact(usize::from(slot));
        let centroid = structure.chunks[c].centroid;
        set_back_at_joints(c, block, centroid, structure.joints.iter(), hull);
        parts += 1;
    }
    assert!(parts > 0, "fixture: the slope foots the upper course");
}

/// Chunk `c`'s contact hull `hull` about `centroid`, `block` its shape: its half-spaces with each
/// face of `block` that one of `c`'s `joints` lies on set back `LOOSE_GAP_M`, and no other
/// ([`contact_hulls_set_back_only_joint_faces_by_the_contact_gap`]).
fn set_back_at_joints<'a>(
    c: usize,
    block: &Block,
    centroid: Vec3,
    joints: impl Iterator<Item = &'a Joint>,
    hull: &Collider,
) {
    // Resolution: f32 construction-frame coordinates (ulp 3.8 µm below 32 m, DERIVED).
    let tolerance = 2e-5;
    let mut expected = BTreeSet::new();
    for joint in joints.filter(|joint| joins(joint, c)) {
        let inward = if joint.normal.dot(centroid - joint.centroid) > 0.0 {
            joint.normal
        } else {
            -joint.normal
        };
        // The face at the joint is the one facing out against the inward direction.
        let (face, &(normal, offset)) = block
            .planes
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| (-inward).dot(a.0).total_cmp(&(-inward).dot(b.0)))
            .unwrap();
        let on_face =
            (normal.dot(joint.centroid) - offset).abs() <= crate::construction::fracture::ON_PLANE;
        if !on_face {
            // A joint on no face sets none back: an anchor's, or on a part one the ground covers
            // (`footed` asserts it). A kind refuses one between chunks on no face of a whole block
            // (`joint_faces`).
            continue;
        }
        expected.insert(face);
    }
    let planes: Vec<_> = block
        .planes
        .iter()
        .enumerate()
        .map(|(face, &(normal, offset))| {
            let gap = if expected.contains(&face) {
                LOOSE_GAP_M
            } else {
                0.0
            };
            (normal, offset - gap)
        })
        .collect();
    // The hull is the set-back half-spaces' intersection: no corner passes one of their planes, so a
    // joint's face left flush fails, and every corner lies on three, so a face moved without a joint
    // fails: its corners lie on two. A face its neighbours' setbacks consume (a bake sliver narrower
    // than the gap) leaves no corner on its plane, and how far the hull ends behind it says nothing.
    for &corner in hull.shape().as_convex_polyhedron().unwrap().points() {
        let at = corner + centroid;
        let mut on = 0;
        for &(normal, offset) in &planes {
            let past = normal.dot(at) - offset;
            assert!(
                past < tolerance,
                "chunk {c}: a corner passes {normal} by {past} m"
            );
            on += usize::from(past.abs() < tolerance);
        }
        assert!(
            on >= 3,
            "chunk {c}: corner {at} lies on {on} set-back planes"
        );
    }
}

/// The game's damage-model rounds march a chunk's occupied hull, standing after its element's first
/// crack and freed alike: contact separation must not shorten either face of a ballistic chord.
/// This reads the colliders reconcile and spawn_group attach, so a ballistic volume on a contact
/// hull fails.
#[test]
fn a_freed_chunks_ballistic_chord_is_its_occupied_chord() {
    let kind = shipped_house();
    let structure = kind.layout.structure(&kind.asset);
    let (_, [c, standing, _]) = fixture_chunks(&kind);
    let (mut app, _) = freed_in_place(&[c], Vec3::ZERO);
    app.insert_resource(Gravity::ZERO);
    app.update();
    let mut volumes = app
        .world_mut()
        .query_filtered::<(&Collider, &ChunkCollider, &ChildOf, Has<Sensor>), With<BallisticVolume>>();
    let colliders: Vec<_> = volumes
        .iter(app.world())
        .filter(|(_, chunk, ..)| [c, standing].contains(&usize::from(chunk.0)))
        .map(|(hull, chunk, parent, sensor)| {
            let freed = app.world().get::<Piece>(parent.parent()).is_some();
            assert_eq!(
                sensor, freed,
                "only a freed chunk's occupied collider is a sensor"
            );
            (usize::from(chunk.0), freed, hull.clone())
        })
        .collect();
    let mut seen: Vec<_> = colliders
        .iter()
        .map(|&(chunk, freed, _)| (chunk, freed))
        .collect();
    seen.sort_unstable();
    let mut expected = [(c, true), (standing, false)];
    expected.sort_unstable();
    assert_eq!(
        seen, expected,
        "one ballistic collider per chunk, freed and standing"
    );
    for (chunk, _, hull) in &colliders {
        // Both hulls lie in the chunk's centroid frame, the collider's own.
        let occupied = chunk_collider(&kind, *chunk, structure.chunks[*chunk].centroid);
        let reach = (kind.layout.blocks[*chunk].max - kind.layout.blocks[*chunk].min).length();
        // Fixture rays in three independent directions through the centroid, long enough to
        // cross this chunk.
        for ray in [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .flat_map(|d| [d, -d])
        {
            let from = -ray * reach;
            let cast = |hull: &Collider| {
                hull.cast_ray(Vec3::ZERO, Quat::IDENTITY, from, ray, reach * 2.0, true)
                    .unwrap()
                    .0
            };
            assert!(
                (cast(hull) - cast(&occupied)).abs() < 1e-5,
                "contact separation changed chunk {chunk}'s ballistic face on {ray}"
            );
        }
    }
}

/// The game's damage model cannot silently discard a malformed empty exit field.
#[test]
#[should_panic(expected = "a recorded cone has its admitted nonempty direction set")]
fn construction_refuses_a_recorded_cone_without_its_direction_set() {
    let (mut app, _) = composed(false);
    let shell = app
        .world_mut()
        .spawn((
            PenetrationMarks::default(),
            crate::ballistics::SpallMarks {
                cones: vec![crate::ballistics::SpallCone {
                    inside: None,
                    origin: Vec3::ZERO,
                    axis: Dir3::Z,
                    field: crate::ballistics::spall_cone::FieldDescriptor::ball(0.0),
                    strength: 1.0,
                    in_contact: false,
                    rays: Vec::new(),
                }],
                burst: None,
            },
        ))
        .id();
    app.world_mut().trigger(ShellMarched {
        shell,
        marks_from: 0,
        cones_from: 0,
        burst: None,
        lines: Vec::new(),
    });
}

/// The game's construction field geometry reduces by ray and source entity, independent of
/// worker assignment or input iteration. Equal-distance stops retain the first source entity.
#[test]
fn field_geometry_is_independent_of_workers_and_owner_iteration() {
    use bevy::tasks::{ParallelSlice, TaskPoolBuilder};
    // Fixture: overlapping columns provide exact distance ties; a translated column adds nearer
    // and farther stops. Two field rays pin source order within each owner.
    let kind = column_construction();
    let mut world = World::new();
    let roots: Vec<_> = (0..3).map(|_| world.spawn_empty().id()).collect();
    let owners: Vec<_> = roots
        .iter()
        .enumerate()
        .map(|(i, &root)| {
            let breakage = Breakage::new(kind.clone(), i as u16);
            let pose = Transform::from_xyz(if i == 2 { -2.0 } else { 0.0 }, 0.0, 0.0);
            let frame = Frame::new(&pose, kind.bounds());
            (root, frame, breakage)
        })
        .collect();
    let deposit = RawDeposit {
        rays: vec![1.0, 2.0]
            .into_iter()
            .map(|energy| RayDeposit {
                end: Vec3::new(0.5, 1.5, 0.0),
                direction: Dir3::NEG_X,
                energy,
                blow: Vec3::NEG_X * energy,
            })
            .collect(),
        blast: Some((
            Vec3::new(4.0, 1.5, 0.0),
            Blast::of(CRUSHING_BLAST_J, 0.05, FIT_ONLY_PRODUCTS),
        )),
        ..default()
    };
    let observe = |geometry| {
        let (fields, stops) = reduce_geometry(geometry, true);
        assert!(!fields.is_empty());
        assert!(stops.iter().flatten().any(|stop| stop.surface.is_some()));
        for (_, field) in &fields {
            assert_eq!(
                field.iter().map(|stop| stop.2).collect::<Vec<_>>(),
                vec![1.0, 2.0]
            );
        }
        let mut stops = stops.into_iter();
        let hits = fracture::trace_blast(
            deposit.blast.unwrap().1,
            fracture::blast_directions(),
            |_| stops.next().unwrap().and_then(|stop| stop.surface),
        );
        (fields, hits)
    };
    let expected = observe(
        owners
            .iter()
            .map(|(root, frame, breakage)| {
                owner_geometry(*root, *frame, breakage, true, &deposit, None)
            })
            .collect(),
    );
    let first = *roots[..2].iter().min().unwrap();
    assert!(
        expected
            .1
            .iter()
            .all(|(stop, _)| !matches!(stop, Stop::Chunk(root, _) if *root != first))
    );
    for threads in [1, 2] {
        let pool = TaskPoolBuilder::new().num_threads(threads).build();
        for reverse in [false, true] {
            let mut order: Vec<_> = owners.iter().collect();
            if reverse {
                order.reverse();
            }
            let geometry = order
                .par_splat_map(&pool, None, |_, owners| {
                    owners
                        .iter()
                        .map(|(root, frame, breakage)| {
                            owner_geometry(*root, *frame, breakage, true, &deposit, None)
                        })
                        .collect::<Vec<_>>()
                })
                .into_iter()
                .flatten()
                .collect();
            assert_eq!(observe(geometry), expected);
        }
    }
}

/// The game's jointless owners still wear, keep drawing holes and launch. Having no internal
/// stress degrees of freedom must not swallow the deposit bookkeeping.
#[test]
fn a_jointless_owner_still_wears_keeps_holes_and_launches() {
    // Fixture: the middle cube of a column, transferred alone with a quarter-volume deposit.
    let kind = column_construction();
    let mut live = Live::new(&kind).group(&ChunkGroup::new(vec![1]));
    let pool = live.state.pool[1];
    let load = Load {
        chunk: 1,
        at: live.structure.chunks[1].centroid,
        crushed: pool / 4.0,
        energy: 0.0,
        blow: Vec3::Z,
        press: Vec3::X,
        peak: None,
        origin: Origin::Field,
    };
    let hole = Hole {
        from: [0; 3],
        to: [1; 3],
        radius: 1,
    };
    let judge = Judge::Springs {
        assessed: &mut Assessed::default(),
        spin: Vec3::ZERO,
        step: STEP,
    };
    let element_of = &kind.layout.element_of;
    let changes = run_laws(element_of, &mut live, judge, &[load], vec![(1, hole)]);
    assert_eq!(live.state.pool[1], pool - load.crushed);
    assert_eq!(live.holes[1], vec![hole]);
    assert!(changes.events.contains(&Event::Hole(1, hole)));
    assert_eq!(live.state.fate[1], Fate::Fallen);
    assert_eq!(changes.groups, vec![(ChunkGroup::new(vec![1]), vec![load])]);
    assert!(changes.failures.is_empty());
    assert_eq!(changes.solves, 0);
}

/// The game's independent construction owners have no cross-owner field effects. Worker count
/// and owner iteration must not change their law state, record, splits or prepared launches.
#[test]
fn owner_laws_and_prepared_groups_do_not_depend_on_worker_assignment() {
    use bevy::tasks::{ParallelSliceMut, TaskPoolBuilder};
    // Fixture: a placed column, a moving pair and a jointless owner, all taking external fields.
    let kind = column_construction();
    let mut world = World::new();
    let roots: Vec<_> = (0..3).map(|_| world.spawn_empty().id()).collect();
    let run = |threads, reverse| {
        let mut cases: Vec<_> = roots
            .iter()
            .enumerate()
            .map(|(i, &root)| {
                let mut breakage = Breakage::new(kind.clone(), i as u16);
                let owned = match i {
                    0 => None,
                    1 => Some(vec![1_u16, 2]),
                    _ => Some(vec![1_u16]),
                };
                if let Some(owned) = &owned {
                    let group = ChunkGroup::new(owned.iter().map(|&c| usize::from(c)).collect());
                    breakage.live = breakage.live.group(&group);
                    breakage.hold = Hold::Moving(Assessed::default());
                }
                // Fixture separated partitions exercise launches and splits without a strength calibration.
                if i < 2 {
                    breakage.live.state.cracked.fill(true);
                    breakage.live.state.separated.fill(true);
                }
                let c = if i == 2 { 1 } else { 2 };
                let taken = Taken {
                    changed: i < 2,
                    line_loads: vec![Load {
                        chunk: c,
                        at: breakage.live.structure.chunks[c].centroid,
                        energy: 0.0,
                        crushed: breakage.live.state.pool[c] / 4.0,
                        blow: Vec3::X * 1000.0,
                        press: Vec3::ZERO,
                        peak: None,
                        origin: Origin::Field,
                    }],
                    ..default()
                };
                (root, breakage, owned, taken)
            })
            .collect();
        if reverse {
            cases.reverse();
        }
        let pool = TaskPoolBuilder::new().num_threads(threads).build();
        let mut results: Vec<_> = cases
            .par_splat_map_mut(&pool, None, |_, cases| {
                cases
                    .iter_mut()
                    .map(|(root, breakage, owned, taken)| {
                        let pose = Transform::IDENTITY;
                        let effect = evaluate_owner(
                            *root,
                            breakage,
                            owned.as_deref(),
                            pose,
                            OwnerInputs {
                                step: STEP,
                                pool: &pool,
                                reusable: &ReusableColliders::Standing(BTreeMap::new()),
                                taken,
                                // Fixture spin, 4 rad/s about the construction's Z.
                                spin: Vec3::Z * 4.0,
                                tick: 1,
                            },
                        );
                        let splits: Vec<_> = effect
                            .split
                            .into_iter()
                            .flat_map(|split| split.children)
                            .map(|(group, live)| (group, live.state))
                            .collect();
                        let departures: Vec<_> = effect
                            .departures
                            .into_iter()
                            .map(prepared_group_state)
                            .collect();
                        (
                            *root,
                            breakage.live.state.clone(),
                            effect.events,
                            effect.fields,
                            splits,
                            departures,
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .into_iter()
            .flatten()
            .collect();
        results.sort_unstable_by_key(|result| result.0);
        results
    };
    let expected = run(1, false);
    assert!(
        expected.iter().any(|result| !result.2.is_empty()),
        "fields change game state"
    );
    assert!(
        expected.iter().any(|result| !result.5.is_empty()),
        "a placed owner prepares a launch"
    );
    assert!(
        expected.iter().any(|result| !result.4.is_empty()),
        "a moving owner prepares a split"
    );
    for threads in [1, 2] {
        for reverse in [false, true] {
            assert_eq!(run(threads, reverse), expected);
        }
    }
}

fn prepared_group_state(prepared: PreparedDeparture) -> impl std::fmt::Debug + PartialEq {
    let departure = prepared.departure;
    let launch = departure.launch;
    (
        (
            departure.construction,
            departure.root,
            departure.tick,
            departure.group,
            departure.live.state,
            departure.live.holes,
        ),
        (
            launch.centroid,
            launch.centre,
            launch.mass_properties.mass,
            launch.mass_properties.angular_inertia_tensor().to_mat3(),
            launch.velocity,
            launch.spin,
        ),
        prepared
            .chunks
            .into_iter()
            .map(|chunk| {
                let occupied = match chunk.occupied {
                    ColliderSource::Rehome(entity) => Err(entity),
                    ColliderSource::Fresh(occupied) => {
                        Ok((occupied.0.mass_properties(1.0), occupied.1, occupied.3))
                    }
                };
                let contact = match chunk.contact {
                    ColliderSource::Rehome(entity) => Err(entity),
                    ColliderSource::Fresh(contact) => {
                        Ok((contact.0.mass_properties(1.0), contact.1, contact.2))
                    }
                };
                (chunk.local, occupied, contact)
            })
            .collect::<Vec<_>>(),
    )
}

/// The game's split preparation must finish in child order with identical geometry, wear and
/// inherited motion on any worker. Ordered retirement and publication rely on those bundles.
#[test]
fn split_preparation_keeps_child_order_and_state_across_workers() {
    use bevy::tasks::TaskPoolBuilder;
    // Fixture: two groups in deliberately non-address order, with wear on the last cube.
    let kind = column_construction();
    let mut breakage = Breakage::new(kind, 7);
    breakage.live.state.pool[2] /= 2.0;
    let groups = [vec![2], vec![0, 1]].map(ChunkGroup::new);
    let split = PendingSplit {
        children: groups
            .iter()
            .map(|group| (group.clone(), breakage.live.freed(group)))
            .collect(),
        tick: 11,
    };
    let root = Transform::from_xyz(20.0, 10.0, -3.0).with_rotation(Quat::from_rotation_y(0.7));
    let motion = ReleasedMotion {
        velocity: Vec3::new(2.0, -3.0, 1.0),
        spin: Vec3::new(0.3, 0.5, -0.2),
        centre: Vec3::new(0.0, 1.5, 0.0),
    };
    // Fixture: each chunk's two colliders, as a piece carries them.
    let mut world = World::new();
    let reusable = ReusableColliders::Piece(
        (0..3)
            .map(|c| (c, [(); 2].map(|_| world.spawn_empty().id())))
            .collect(),
    );
    let run = |threads| {
        let pool = TaskPoolBuilder::new().num_threads(threads).build();
        let prepared = split.prepare(
            &pool,
            &breakage,
            breakage.construction,
            root,
            motion,
            &reusable,
        );
        assert_eq!(
            prepared
                .iter()
                .map(|prepared| &prepared.departure.group)
                .collect::<Vec<_>>(),
            groups.iter().collect::<Vec<_>>()
        );
        prepared
            .into_iter()
            .map(prepared_group_state)
            .collect::<Vec<_>>()
    };
    assert_eq!(run(1), run(2));
}

/// The game's environment destruction: a moving group's support check floods from what the
/// ground holds, so a group that left held would keep the matter joined to its held member out of
/// every group its split carries. Its one constructor, `Live::group`, refuses a member on a closed
/// ground joint or buried. Fixture: the column, whose base chunk is anchored; then the column sunk
/// a metre, its base chunk buried and its anchor parted. Mutant: either half of the check
/// removed, the group built and later retired with no child carrying that matter.
#[test]
fn a_group_the_ground_holds_cannot_leave() {
    let refusal = |live: &Live| {
        let group = ChunkGroup::new(vec![0, 1]);
        let payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| live.group(&group)))
            .err()
            .expect("the constructor refuses a group the ground holds");
        *payload.downcast::<String>().expect("an assert's message")
    };
    let anchored = Live::new(&column_construction());
    assert!(!anchored.structure.buried(0), "level ground buries no cube");
    assert!(refusal(&anchored).starts_with("chunk 0 leaves held by the ground"));
    let mut sunk = Live::new(&crate::construction::tests::column_construction_from(-1.0));
    assert!(
        sunk.structure.buried(0),
        "no corner of the base cube lies over the ground line"
    );
    for (j, joint) in sunk.structure.joints.iter().enumerate() {
        sunk.state.separated[j] |= joint.b == Side::Ground;
    }
    assert!(refusal(&sunk).starts_with("chunk 0 leaves held by the ground"));
}

/// The game's environment destruction: a moving group's split carries every chunk the tick's
/// strikes left it, each once, because the parent retires as its children spawn: a chunk no child
/// carries leaves the server with no event a replica reads. The state that drops one is the one
/// `Live::group` refuses ([`a_group_the_ground_holds_cannot_leave`]), so the fixture writes it past
/// the constructor: the column freed whole, then its base chunk buried, which holds the column, so
/// the support check finds no group. Mutant: the reader's assert removed, the piece retired with
/// no child.
#[test]
#[should_panic(expected = "a split moves matter and never drops it")]
fn a_split_carries_every_standing_chunk() {
    let mut breakage = Breakage::new(column_construction(), 0);
    breakage.live = breakage.live.freed(&ChunkGroup::new(vec![0, 1, 2]));
    breakage.live.structure = Arc::new(breakage.live.structure.burying(&[true, false, false]));
    evaluate_owner(
        Entity::PLACEHOLDER,
        &mut breakage,
        Some(&[0, 1, 2]),
        Transform::IDENTITY,
        OwnerInputs {
            pool: &bevy::tasks::TaskPool::new(),
            reusable: &ReusableColliders::Standing(BTreeMap::new()),
            taken: &Taken::default(),
            spin: Vec3::ZERO,
            tick: 1,
            step: STEP,
        },
    );
}

/// Replicas rely on append-only records within one generation; silently resetting colliders
/// on a shortening would conceal a broken record writer.
#[test]
#[should_panic(expected = "a construction record never shrinks within its generation")]
fn deriving_a_shorter_same_generation_record_is_a_bug() {
    let mut app = App::new();
    app.add_plugins(TaskPoolPlugin::default())
        .init_resource::<Record>()
        .add_systems(Update, derive_from_record);
    app.world_mut()
        .spawn(Breakage::new(column_construction(), 3));
    app.world_mut()
        .resource_mut::<Record>()
        .entries
        .push(Entry {
            construction: 3,
            event: Event::Wear(0),
            tick: 0,
        });
    app.update();
    app.world_mut().resource_mut::<Record>().entries.clear();
    app.update();
}

/// The game's damage model reads the same occupied matter while intact, released, and asleep at
/// a different pose. Flight, field, corridor and aim consumers rely on the common constructors
/// keeping that geometry readable. Fixture support loss isolates the column's middle chunk.
#[test]
fn occupied_matter_queries_follow_common_release_and_sleeping_pose() {
    let kind = column_construction();
    let (mut app, root) = composed_kind(false, &kind);
    app.update();
    app.update();
    let occupied = |app: &mut App, owner| {
        app.world_mut()
            .query::<(Entity, &ChildOf, &BallisticVolume)>()
            .iter(app.world())
            .find(|(_, parent, _)| parent.parent() == owner)
            .unwrap()
            .0
    };
    let volume = occupied(&mut app, root);
    crate::ballistics::assert_occupied_matter_queries(&mut app, volume);
    let chunk = kind.layout.blocks.len() / 2; // Fixture: the column's middle cube.
    isolate(&mut app, root, &[chunk]);
    app.update();
    app.update();
    let owner = app
        .world_mut()
        .query::<(Entity, &Piece)>()
        .iter(app.world())
        .find(|(_, piece)| piece.chunks == [chunk as u16])
        .expect("common support loss releases the isolated chunk")
        .0;
    // Fixture poses separate the released chunk from all other matter, then turn it sideways.
    for (at, turn, sleeping) in [
        (Vec3::new(10.0, 5.0, 3.0), Quat::IDENTITY, false),
        (
            Vec3::new(15.0, 2.0, 4.0),
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            true,
        ),
    ] {
        app.world_mut().entity_mut(owner).insert((
            Transform::from_translation(at).with_rotation(turn),
            Position(at),
            Rotation(turn),
            LinearVelocity::ZERO,
            AngularVelocity::ZERO,
        ));
        app.update();
        app.update();
        if sleeping {
            app.world_mut().entity_mut(owner).insert(Sleeping);
            app.update();
            app.update();
            assert!(app.world().get::<Sleeping>(owner).is_some());
        }
        let volume = occupied(&mut app, owner);
        crate::ballistics::assert_occupied_matter_queries(&mut app, volume);
    }
}

/// Collider preparation and its committed geometry are independent of worker assignment.
/// The existing march/refit witness checks same-update visibility through the shipped plugin.
#[test]
fn reconciliation_prepares_the_same_ordered_geometry_across_workers() {
    use bevy::ecs::system::RunSystemOnce;
    use bevy::tasks::TaskPoolBuilder;
    let run = |threads| {
        let kind = column_construction();
        let (mut app, first) = composed_kind(false, &kind);
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, app.world());
        let second = crate::construction::spawn(
            &mut commands,
            &kind,
            MapInstance {
                id: "fixture-second".into(),
                ordinal: 2,
            },
            Isometry3d::from_translation(Vec3::new(5.0, 0.0, 0.0)),
            Site::Level,
        );
        queue.apply(app.world_mut());
        {
            let mut breakage = app.world_mut().get_mut::<Breakage>(first).unwrap();
            breakage.live.swapped.fill(true);
            breakage.live.state.fate[0] = Fate::Dust;
        }
        // Leave the other owner intact to prepare both element and chunk effects.
        let children: Vec<_> = app
            .world()
            .get::<Children>(second)
            .unwrap()
            .iter()
            .collect();
        for child in children {
            app.world_mut().despawn(child);
        }
        app.world_mut()
            .run_system_once(
                move |owners: Query<
                    (Entity, &Transform, &Breakage, Option<&Children>),
                    (Changed<Breakage>, Without<Piece>),
                >,
                      elements: Query<&Element>,
                      chunks: Query<&ChunkCollider>,
                      mut commands: Commands| {
                    let pool = TaskPoolBuilder::new().num_threads(threads).build();
                    for change in prepare_reconciliations(&pool, &owners, &elements, &chunks)
                        .into_iter()
                        .flat_map(|(_, changes)| changes)
                    {
                        change.apply(&mut commands);
                    }
                },
            )
            .unwrap();
        let world = app.world_mut();
        let mut result: Vec<_> = world
            .query::<(
                &ChildOf,
                Option<&Element>,
                Option<&ChunkCollider>,
                &Collider,
                &Position,
                &Rotation,
                &Friction,
            )>()
            .iter(world)
            .map(
                |(parent, element, chunk, collider, position, rotation, friction)| {
                    let ordinal = world.get::<Breakage>(parent.parent()).unwrap().construction;
                    let aabb = collider.aabb(position.0, *rotation, 0.0);
                    (
                        ordinal,
                        element.map(|e| e.0),
                        chunk.map(|c| c.0),
                        position.0,
                        rotation.0,
                        aabb.min,
                        aabb.max,
                        *friction,
                    )
                },
            )
            .collect();
        result.sort_by_key(|(ordinal, element, chunk, ..)| (*ordinal, *element, *chunk));
        assert!(result.iter().any(|(_, element, ..)| element.is_some()));
        assert!(result.iter().any(|(_, _, chunk, ..)| chunk.is_some()));
        result
    };
    assert_eq!(run(1), run(2));
}

/// The game's fracture work is spent once across departing owners. Copying the complete work
/// onto each side, or adding source-point energies instead of coherent impulses, fails this gate.
#[test]
fn released_owners_share_one_openings_work_and_each_load_has_one_owner() {
    let material = Material::shipped("Brick", crate::construction::schema::SurfaceFrame::Upright);
    // Fixture: two unit-volume nodes, a unit-area seam and a central impulse on each side.
    let area = 1.0;
    let mass = material.density;
    let work = material.seam.fracture_energy * area;
    let impulse = (4.0 * work * mass).sqrt();
    let chunks = [-0.5, 0.5].map(|x| Chunk {
        volume: 1.0,
        mass,
        centroid: Vec3::X * x,
        material,
    });
    let joint = Joint {
        a: 0,
        b: Side::Chunk(1),
        area,
        centroid: Vec3::ZERO,
        normal: Vec3::X,
        bond: Bond::Bonded(material.seam),
    };
    let structure = Structure::fixture(chunks.to_vec(), vec![joint]);
    let loads: Vec<_> = structure
        .chunks
        .iter()
        .enumerate()
        .map(|(chunk, c)| Load {
            chunk,
            at: c.centroid,
            blow: Vec3::X * impulse,
            press: Vec3::ZERO,
            energy: 0.0,
            crushed: 0.0,
            peak: None,
            origin: Origin::Field,
        })
        .collect();
    let failures = [fracture::Failure {
        joint: 0,
        cause: fracture::Cause::Tension,
        demand: material.seam.tensile,
        capacity: material.seam.tensile,
        work,
        paid: true,
    }];
    let groups = departure_loads(
        &structure,
        vec![ChunkGroup::new(vec![0]), ChunkGroup::new(vec![1])],
        &loads,
        &failures,
    );
    assert_eq!(
        groups.iter().map(|(_, loads)| loads.len()).sum::<usize>(),
        loads.len()
    );
    let initial: f32 = loads
        .iter()
        .map(|l| l.blow.length_squared() / (2.0 * mass))
        .sum();
    let remaining: f32 = groups
        .iter()
        .flat_map(|(_, loads)| loads)
        .map(|l| l.blow.length_squared() / (2.0 * mass))
        .sum();
    assert!(
        (initial - remaining - work).abs() <= 1e-5 * work,
        "{initial} - {remaining} != {work}"
    );
}

/// The deposits' every-tick scan ([`apply_deposits`]) runs a moving group's laws without a deposit
/// exactly when they need a tick, or when its spin in its own frame is not the spin they last ran at.
/// The structure check relies on the first (a turning group's loads follow its
/// spin) and settled rubble's tick on the second (nothing reruns at rest). Mutants: the need unset,
/// unread or not refreshed by a law run, the spin not stored, the spin read in the world frame.
/// Fixture spin and turn.
#[test]
fn the_deposits_scan_runs_exactly_the_laws_an_owner_needs() {
    use bevy::ecs::system::RunSystemOnce;
    let kind = column_construction();
    let (mut app, _) = composed_kind(false, &kind);
    app.world_mut().init_resource::<Stages>();
    let live = Live::new(&kind);
    let structure = &live.structure;
    let free = (0..structure.chunks.len())
        .find(|&c| !(structure.joints.iter()).any(|j| j.a == c && matches!(j.b, Side::Ground)))
        .expect("a column chunk off the ground");
    {
        let world = app.world_mut();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        let at = Transform::from_xyz(30.0, 0.0, 0.0);
        let still = launch(&kind, &live, &[free], &[]);
        spawn_piece(&mut commands, &kind, (3, at), &[free], still);
        queue.apply(world);
    }
    let piece = app
        .world_mut()
        .query_filtered::<Entity, With<Piece>>()
        .single(app.world())
        .expect("one piece");
    let counted = |app: &App| {
        app.world().resource::<Stages>().take_counts().values[Work::AssessedOwners as usize]
    };
    let assessed = |app: &mut App| {
        counted(app);
        app.world_mut().run_system_once(apply_deposits).unwrap();
        counted(app)
    };
    counted(&app);
    app.update();
    app.update();
    assert_eq!(counted(&app), 1, "a new group's assessment, built once");
    assert_eq!(assessed(&mut app), 0, "every owner rests");
    app.world_mut()
        .entity_mut(piece)
        .insert(AngularVelocity(Vec3::Z * 2.0));
    assert_eq!(assessed(&mut app), 1, "a spin its laws have not run at");
    assert_eq!(assessed(&mut app), 0, "the spin they last ran at");
    // Turned, its world spin unchanged: its spin in its frame changed.
    app.world_mut()
        .entity_mut(piece)
        .insert(Rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)));
    assert_eq!(assessed(&mut app), 1, "a spin read in the group's frame");
    assert_eq!(
        assessed(&mut app),
        0,
        "the spin they ran at, in the group's frame"
    );
}

/// Fixture: a column scaled uniformly, with geometry, mass and joint areas kept consistent.
fn scaled_column(scale: f32) -> Arc<ConstructionKind> {
    let column = column_construction().asset.clone();
    Arc::new(crate::construction::tests::scaled(column, scale).expect("a scaled column loads"))
}

/// The game's environment destruction: a block the contact law frees leaves at rest as one
/// server body of its occupied mass, its internal seams untouched and its ledger entries at its
/// tick. Mutants: a body weighed by its contact hulls, the block's own seams parted, a launch.
#[test]
fn a_freed_block_leaves_at_rest_with_its_occupied_mass() {
    let kind = column_construction();
    let (mut app, root) = composed_kind(false, &kind);
    crate::headless_test::start_fixed_clock(&mut app);
    app.update(); // Bevy's first real-time update initializes its clock with zero delta.
    app.update();
    let mut owner = app.world_mut().get_mut::<Breakage>(root).unwrap();
    let mut record = Record::default();
    // Fixture: the upper pair leaves.
    let group = ChunkGroup::new(vec![1, 2]);
    let expected_mass: f32 = group.iter().map(|&c| kind.hulls.occupied(c).1.mass).sum();
    let cut = bounded::cut(&mut owner, &group, 7, &mut record.entries);
    let departures = bounded::depart(
        &owner,
        Transform::IDENTITY,
        cut,
        7,
        &ReusableColliders::Standing(BTreeMap::new()),
    );
    assert_eq!(departures.len(), 1);
    let launched = &departures[0].departure;
    assert_eq!(launched.group, group);
    assert_eq!(
        (launched.launch.velocity, launched.launch.spin),
        (Vec3::ZERO, Vec3::ZERO)
    );
    let internal = kind
        .layout
        .joints
        .iter()
        .position(|j| group.contains(&j.a) && matches!(j.b, Side::Chunk(b) if group.contains(&b)))
        .unwrap();
    assert!(!owner.live.state.separated[internal]);
    for &c in &group {
        assert_eq!(owner.live.state.fate[c], Fate::Fallen);
    }
    assert!(record.entries.iter().all(|entry| entry.tick == 7));
    assert!(
        record
            .entries
            .iter()
            .all(|entry| !matches!(entry.event, Event::Dust(_)))
    );
    spawn_departures(&mut app, departures);
    app.update();
    let (piece, mass) = app
        .world_mut()
        .query::<(&Piece, &ComputedMass)>()
        .single(app.world())
        .unwrap();
    assert_eq!(piece.chunks, [1, 2]);
    assert!(
        (mass.value() / expected_mass - 1.0).abs() < 1e-5,
        "occupied mass: {} kg on the server, {expected_mass} kg in the freed source geometry",
        mass.value()
    );
}

#[derive(Debug, PartialEq)]
struct ChunkFact {
    owner: Vec<u16>,
    chunk: u16,
    sensor: bool,
    points: Vec<Vec3>,
    layers: CollisionLayers,
    friction: Option<Friction>,
    volume: Option<(String, crate::ballistics::VolumeMaterial)>,
    /// A contact collider's insertion-hook mass; a sensor's adds nothing to its body.
    cached_mass: Option<ColliderMassProperties>,
}
fn chunk_facts(world: &mut World) -> Vec<ChunkFact> {
    let mut facts: Vec<_> = world
        .query::<(
            Entity,
            &ChildOf,
            &ChunkCollider,
            &Collider,
            &CollisionLayers,
            Has<Sensor>,
            Option<&Friction>,
            Option<&BallisticVolume>,
            &ColliderOf,
            &ColliderMassProperties,
        )>()
        .iter(world)
        .filter_map(
            |(
                entity,
                parent,
                chunk,
                collider,
                layers,
                sensor,
                friction,
                volume,
                of,
                cached_mass,
            )| {
                let piece = world.get::<Piece>(parent.parent())?;
                assert_eq!(
                    of.body,
                    parent.parent(),
                    "physics and hierarchy name the same owner"
                );
                assert_eq!(
                    sensor,
                    volume.is_some(),
                    "a freed chunk's occupied collider meets rounds and no contact"
                );
                let breakage = world.get::<Breakage>(parent.parent()).unwrap();
                let c = usize::from(chunk.0);
                let expected = if sensor {
                    assert_eq!(
                        *layers,
                        CollisionLayers::new([Layer::Armor], LayerMask::NONE)
                    );
                    &breakage.kind.hulls.occupied(c).0
                } else {
                    assert_eq!(*layers, piece_layers());
                    breakage.kind.hulls.contact(c)
                };
                assert_eq!(
                    collider.shape().as_convex_polyhedron().unwrap().points(),
                    expected.shape().as_convex_polyhedron().unwrap().points(),
                    "batching retains the occupied and inset contact shapes from construction data"
                );
                assert_eq!(friction, Some(&breakage.kind.chunk_friction(c)));
                assert_eq!(
                    world.get::<Transform>(entity).unwrap().translation,
                    breakage.kind.structure.chunks[usize::from(chunk.0)].centroid - breakage.origin
                );
                Some(ChunkFact {
                    owner: piece.chunks.clone(),
                    chunk: chunk.0,
                    sensor,
                    points: collider
                        .shape_scaled()
                        .as_convex_polyhedron()
                        .unwrap()
                        .points()
                        .to_vec(),
                    layers: *layers,
                    friction: friction.copied(),
                    volume: volume.map(|v| (v.substance.clone(), v.material)),
                    cached_mass: (!sensor).then_some(*cached_mass),
                })
            },
        )
        .collect();
    facts.sort_by_key(|f| (f.chunk, f.sensor));
    facts
}

/// Driving reads these before Avian prepares physics. Every fresh or reused
/// departure must already hold its complete occupied properties, including split children.
fn assert_spawned_group_properties(world: &mut World) {
    let mut chunks = world.query::<(Entity, &ChildOf, &ChunkCollider, Has<Sensor>)>();
    for (entity, piece, owner, mass, inertia, com, colliders) in world
        .query::<(
            Entity,
            &Piece,
            &Breakage,
            &ComputedMass,
            &avian3d::prelude::ComputedAngularInertia,
            &avian3d::prelude::ComputedCenterOfMass,
            &RigidBodyColliders,
        )>()
        .iter(world)
    {
        let unique: BTreeSet<_> = colliders.iter().collect();
        assert_eq!(
            colliders.len(),
            unique.len(),
            "the body's attachment list has no duplicate collider"
        );
        assert_eq!(
            unique.len(),
            2 * piece.chunks.len(),
            "every occupied and contact collider is attached before physics or retirement"
        );
        let members: Vec<_> = chunks
            .iter(world)
            .filter(|(_, parent, ..)| parent.parent() == entity)
            .collect();
        assert_eq!(
            unique,
            members.iter().map(|(entity, ..)| *entity).collect(),
            "the physics list names exactly this group's live chunk colliders"
        );
        assert_eq!(
            members
                .iter()
                .map(|(_, _, chunk, sensor)| (chunk.0, *sensor))
                .collect::<BTreeSet<_>>(),
            piece
                .chunks
                .iter()
                .flat_map(|&c| [(c, false), (c, true)])
                .collect(),
            "each chunk contributes its own occupied and contact collider"
        );
        let group: Vec<_> = piece.chunks.iter().map(|&c| usize::from(c)).collect();
        let expected = launch(&owner.kind, &owner.live, &group, &[]).mass_properties;
        // Resolution: convex integration, diagonalization and f32 quaternion rounding at fixture scale.
        let tolerance = 1e-5;
        assert!(
            (mass.value() - expected.mass).abs() <= expected.mass * tolerance,
            "complete occupied mass is ready at spawn: {} vs {}",
            mass.value(),
            expected.mass
        );
        let expected_inertia = expected.angular_inertia_tensor().to_mat3();
        let scale = expected_inertia
            .to_cols_array()
            .into_iter()
            .map(f32::abs)
            .fold(0.0, f32::max);
        assert!(
            (inertia.tensor().to_mat3() - expected_inertia)
                .to_cols_array()
                .into_iter()
                .all(|v| v.abs() <= scale * tolerance),
            "complete occupied inertia is ready at spawn"
        );
        assert!(
            (com.0 - expected.center_of_mass).length() <= tolerance,
            "occupied COM is ready in the new body's frame"
        );
    }
}

/// Settle `root`, then mark every element replaced so `reconcile` gives each chunk its standing
/// collider.
fn install_standing_colliders(app: &mut App, root: Entity) {
    use bevy::ecs::system::RunSystemOnce;
    app.update();
    app.update();
    app.world_mut()
        .get_mut::<Breakage>(root)
        .unwrap()
        .live
        .swapped
        .fill(true);
    app.world_mut().run_system_once(reconcile).unwrap();
}

/// The game's environment destruction model: bookkeeping may reuse entity IDs, but every
/// physics tick retains the same chunk shapes, ownership, material and solver properties.
/// Fresh departure is also exercised: an intact element has no per-chunk entities to reuse.
#[test]
fn departure_and_split_preserve_each_chunks_collider_contract() {
    use bevy::ecs::system::{RunSystemOnce, SystemState};
    #[derive(Resource, Default)]
    struct ShapeInsertions(usize);
    let run = |reuse: bool| {
        let kind = column_construction();
        let (mut app, root) = composed_kind(false, &kind);
        // Fixture: a nontrivial parent pose challenges world-to-local initialization.
        let frame =
            Transform::from_xyz(20.0, 7.0, -13.0).with_rotation(Quat::from_rotation_y(0.37));
        app.world_mut().entity_mut(root).insert((
            frame,
            Position(frame.translation),
            Rotation(frame.rotation),
        ));
        install_standing_colliders(&mut app, root);
        app.init_resource::<ShapeInsertions>().add_observer(
            |_: On<Insert<Collider>>, mut insertions: ResMut<ShapeInsertions>| insertions.0 += 1,
        );
        // Fixture: the upper two members leave together, then split into individual bodies.
        let group = ChunkGroup::new(vec![1, 2]);
        let mut query = SystemState::<ChunkChildren>::new(app.world_mut());
        let ReusableColliders::Standing(standing) = reusable_colliders(
            app.world().get::<Children>(root),
            &query.get(app.world()).unwrap(),
        ) else {
            panic!("a placed construction's colliders are a standing owner's");
        };
        let old: Vec<_> = standing
            .iter()
            .filter(|(chunk, _)| group.contains(&usize::from(**chunk)))
            .map(|(_, &entity)| entity)
            .collect();
        let departure = {
            let mut body = app.world_mut().get_mut::<Breakage>(root).unwrap();
            for &c in &group {
                body.live.state.fate[c] = Fate::Fallen;
            }
            Departure {
                kind: kind.clone(),
                construction: body.construction,
                root: frame,
                live: body.live.group(&group),
                launch: launch(&kind, &body.live, &group, &[]),
                group,
                tick: 0,
            }
        };
        let reusable = ReusableColliders::Standing(if reuse { standing } else { BTreeMap::new() });
        spawn_departures(&mut app, vec![prepare_group(departure, &reusable)]);
        assert_spawned_group_properties(app.world_mut());
        app.world_mut().run_system_once(reconcile).unwrap();
        if reuse {
            assert!(
                old.iter()
                    .all(|&e| app.world().get::<Collider>(e).is_some()),
                "departing chunk entities survive the handoff"
            );
        }
        assert_eq!(
            app.world().resource::<ShapeInsertions>().0,
            if reuse { 2 } else { 4 },
            "a departure rehomes each occupied collider without replacing its shape and adds \
             one contact collider"
        );
        app.world_mut().resource_mut::<ShapeInsertions>().0 = 0;
        let mut snapshots = vec![chunk_facts(app.world_mut())];
        assert_eq!(
            snapshots[0].len(),
            4,
            "each freed chunk has one occupied and one contact collider"
        );
        for _ in 0..2 {
            app.update();
            snapshots.push(chunk_facts(app.world_mut()));
        }
        let parent = app
            .world_mut()
            .query_filtered::<Entity, With<Piece>>()
            .single(app.world())
            .unwrap();
        let old: Vec<_> = app
            .world()
            .get::<Children>(parent)
            .unwrap()
            .iter()
            .collect();
        let children = {
            let body = app.world().get::<Breakage>(parent).unwrap();
            [vec![1], vec![2]]
                .into_iter()
                .map(ChunkGroup::new)
                .map(|g| {
                    let live = body.live.group(&g);
                    (g, live)
                })
                .collect()
        };
        app.world_mut()
            .entity_mut(parent)
            .insert(PendingSplit { children, tick: 1 });
        app.world_mut().run_system_once(split_groups).unwrap();
        assert_spawned_group_properties(app.world_mut());
        assert!(
            old.iter()
                .all(|&e| app.world().get::<Collider>(e).is_some()),
            "split children survive their previous body's retirement"
        );
        assert_eq!(
            app.world().resource::<ShapeInsertions>().0,
            0,
            "splitting keeps every chunk's permanent shape"
        );
        snapshots.push(chunk_facts(app.world_mut()));
        for _ in 0..2 {
            app.update();
            snapshots.push(chunk_facts(app.world_mut()));
        }
        assert!(snapshots.iter().all(|snapshot| snapshot.len() == 4));
        snapshots
    };
    assert_eq!(run(false), run(true));
}

/// The game's environment destruction model: the shipped law/refit chain must transfer a
/// standing collider before reconciliation can delete it; direct helper coverage is insufficient.
#[test]
fn the_law_installer_reuses_departing_standing_colliders() {
    let kind = column_construction();
    let (mut app, root) = composed_kind(false, &kind);
    install_standing_colliders(&mut app, root);
    // Fixture: the upper member is free when its sole support seam separates.
    let chunk = 2;
    let old = app
        .world()
        .get::<Children>(root)
        .unwrap()
        .iter()
        .find(|&e| {
            app.world()
                .get::<ChunkCollider>(e)
                .is_some_and(|c| c.0 == chunk)
        })
        .unwrap();
    isolate(&mut app, root, &[usize::from(chunk)]);
    app.update();
    let parent = app
        .world()
        .get::<ChildOf>(old)
        .expect("a departing collider survives reconciliation")
        .parent();
    assert!(app.world().get::<Piece>(parent).is_some());
    assert_eq!(app.world().get::<ColliderOf>(old).unwrap().body, parent);
}

/// The game's environment destruction: removing a middle support frees the crown immediately,
/// before reconciliation can construct a standing collider for it, and the shared ledger derives
/// both departures. Fixture: the column at 0.02 scale, so each freed chunk is far smaller than any
/// chunk a bake ships. Mutants: the disconnected crown left standing, a chunk leaving twice, a
/// fragment dropped at departure for its size.
#[test]
fn a_cut_frees_unsupported_matter_without_building_standing_colliders() {
    use bevy::ecs::system::RunSystemOnce;
    let kind = scaled_column(0.02);
    let (mut app, root) = composed_kind(false, &kind);
    app.update();
    app.update();
    let mut record = Record::default();
    let departures = {
        let mut owner = app.world_mut().get_mut::<Breakage>(root).unwrap();
        let cut = bounded::cut(
            &mut owner,
            &ChunkGroup::new(vec![1]),
            7,
            &mut record.entries,
        );
        bounded::depart(
            &owner,
            Transform::IDENTITY,
            cut,
            7,
            &ReusableColliders::Standing(BTreeMap::new()),
        )
    };
    let freed: Vec<_> = departures
        .iter()
        .flat_map(|p| p.departure.group.iter().copied())
        .collect();
    assert_eq!(freed.len(), 2, "every freed chunk leaves exactly once");
    assert_eq!(
        freed.into_iter().collect::<BTreeSet<_>>(),
        BTreeSet::from([1, 2]),
        "the cut and the matter it disconnected both leave before reconciliation"
    );
    spawn_departures(&mut app, departures);
    app.world_mut().run_system_once(reconcile).unwrap();
    for (chunk, parent) in app
        .world_mut()
        .query::<(&ChunkCollider, &ChildOf)>()
        .iter(app.world())
    {
        assert_eq!(
            app.world().get::<Piece>(parent.parent()).is_some(),
            chunk.0 != 0,
            "only grounded matter needs a standing collider"
        );
    }
    let mut shape = Shape::intact(&kind.layout);
    for entry in record.entries {
        shape.apply(entry.event, &kind.layout);
    }
    let construction = app.world().get::<Breakage>(root).unwrap().construction;
    shape.derive_departures(&kind.layout, &Live::new(&kind), construction);
    assert_eq!(
        shape.fate,
        app.world().get::<Breakage>(root).unwrap().live.state.fate,
        "the shared ledger derives every immediate departure"
    );
}

/// The game's scenery recorder distinguishes retained collider reassignment from fresh shapes;
/// the server's split-work census must count each reused entity exactly once at application.
#[test]
fn collider_batch_counts_rehomed_entities_and_excludes_fresh_shapes() {
    let mut world = World::new();
    world.init_resource::<Stages>();
    let former = world.spawn_empty().id();
    let next = world.spawn_empty().id();
    let retained = world
        .spawn((Collider::cuboid(1.0, 1.0, 1.0), ChildOf(former)))
        .id();
    let pose = || {
        (
            Position(Vec3::ZERO),
            Rotation(Quat::IDENTITY),
            GlobalTransform::IDENTITY,
        )
    };
    let mut batch = ColliderBatch::default();
    batch.push(
        ColliderSource::Fresh(Collider::cuboid(1.0, 1.0, 1.0)),
        ChildOf(next),
        pose(),
    );
    batch.push(ColliderSource::Rehome(retained), ChildOf(next), pose());
    batch.apply(&mut world);
    let counts = serde_json::to_value(world.resource::<Stages>().take_counts()).unwrap();
    assert_eq!(counts["rehomed_colliders"], 1);
    assert_eq!(world.get::<ChildOf>(retained).unwrap().parent(), next);
    assert_eq!(
        world.resource::<Stages>().take_counts().values[Work::RehomedColliders as usize],
        0
    );
}

/// Staging is invisible to what follows a rehome: the members that stay keep their order, the
/// new owner lists the leaving members in leaving order, and each leaving member is its former
/// owner's last when its hook runs, which is what makes that hook's scan and remove constant.
/// Split determinism relies on both orders: Avian walks them and despawns follow them.
#[test]
fn staged_members_leave_from_the_back_and_the_rest_keep_their_order() {
    let rehome = |staged: bool| {
        let mut world = World::new();
        let [old, new] = [(); 2].map(|()| world.spawn_empty().id());
        // Fixture: six members, three leaving out of list order.
        let members: Vec<_> = (0..6).map(|_| world.spawn(ChildOf(old)).id()).collect();
        let leaving = [members[1], members[4], members[0]];
        if staged {
            let turns = leaving.iter().copied().zip(0..).collect();
            stage_leaving::<Children>(&mut world, old, &turns);
        }
        for member in leaving {
            if staged {
                assert_eq!(world.get::<Children>(old).unwrap().last(), Some(&member));
            }
            world.entity_mut(member).insert(ChildOf(new));
        }
        let list = |owner| world.get::<Children>(owner).unwrap().to_vec();
        assert_eq!(list(new), leaving);
        assert_eq!(list(old), [members[2], members[3], members[5]]);
        (list(old), list(new))
    };
    assert_eq!(rehome(true), rehome(false));
}

/// THE SOIL HOLDS ONLY WHAT IS IN IT (the game's environment destruction model). A site classes
/// each chunk by its corners against the ground line its owner states: clear with no corner under,
/// buried with none over, and footed between, the part over the ground standing for it
/// ([`fracture::Footing`]). A footed chunk holds by exactly one ground hold, its baked anchors or
/// one seam foot on the ground; no closed joint joins it to the matter the soil holds; nothing is
/// loose at spawn. The bound (`fracture::bound`) and the support solve rely on it. Fixtures: the
/// shipped house on ground rising 0.25 m a metre along world x, its root lifted off it until one
/// chunk's lowest corner lies half the ground line under it, judged against the same plane stated
/// analytically, and a rooted column the same ground crosses at its base.
/// Mutants: the centroid rule (a chunk with its centroid under and a corner over buried); a seam
/// foot beside an anchor; a joint under the cut left bearing; `ON_PLANE` as the ground line.
#[test]
fn the_soil_holds_only_what_is_in_it() {
    const RISE: f32 = 0.25;
    let line = crate::avian_ext::narrow_phase::touching_distance();
    let grid = crate::construction::tests::planar_ground(RISE);
    let depth = |pose: Isometry3d, corner: Vec3| {
        let world = pose * corner;
        RISE * world.x - world.y
    };
    let kind = shipped_house();
    // Fixture: a root off the origin and turned 0.4 rad, so no wall lies square to the slope.
    let at = Vec3::new(3.0, 0.0, -2.0);
    let lifted =
        |lift: f32| Isometry3d::new(at.with_y(RISE * at.x + lift), Quat::from_rotation_y(0.4));
    let lift = (kind.layout.blocks.iter())
        .map(|block| {
            let lowest = (block.points.iter())
                .map(|&p| depth(lifted(0.0), p))
                .fold(f32::NEG_INFINITY, f32::max);
            lowest - line / 2.0
        })
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .expect("the house has chunks");
    let pose = lifted(lift);
    let sited = Breakage::sited(kind.clone(), 0, Site::Terrain(&grid, pose)).expect(FIXTURE_FOOTS);
    let (structure, state) = (&sited.live.structure, &sited.live.state);
    let (mut covered, mut shallow) = (0, 0);
    for (c, block) in kind.layout.blocks.iter().enumerate() {
        let depths: Vec<f32> = block.points.iter().map(|&p| depth(pose, p)).collect();
        // Resolution: a corner within a millimetre of the line is either side of it by the grid's
        // triangle arithmetic; the fixture's chunks are judged by the rest.
        if depths.iter().any(|d| (d.abs() - line).abs() < 1e-3) {
            continue;
        }
        let footing = structure.footing(c);
        if depths.iter().all(|&d| d <= line) {
            assert_eq!(
                footing,
                Footing::Clear,
                "chunk {c}: no corner under, {depths:?}"
            );
            shallow += usize::from(depths.iter().any(|&d| d > fracture::ON_PLANE));
        } else if depths.iter().all(|&d| d >= -line) {
            assert_eq!(
                footing,
                Footing::Buried,
                "chunk {c}: no corner over, {depths:?}"
            );
        } else {
            assert_ne!(footing, Footing::Clear, "chunk {c}: corners under and over");
            let under = depth(pose, block.moments().1) > 0.0;
            covered += usize::from(under && matches!(footing, Footing::Footed(_)));
        }
    }
    assert!(
        covered > 0,
        "the slope foots a chunk whose centroid it covers, which the centroid rule buries"
    );
    assert!(
        shallow > 0,
        "the slope sets a corner under the ground by less than the line, or `ON_PLANE` could \
         stand in for it"
    );
    for c in
        (0..structure.chunks.len()).filter(|&c| matches!(structure.footing(c), Footing::Footed(_)))
    {
        let anchors = (structure.joints.baked().iter())
            .filter(|joint| joint.a == c && joint.b == Side::Ground)
            .count();
        let feet: Vec<&Joint> = (structure.joints.own().iter())
            .filter(|joint| joint.a == c)
            .collect();
        assert!(
            (anchors > 0 && feet.is_empty()) || (anchors == 0 && feet.len() == 1),
            "footed chunk {c} holds by one ground hold: {anchors} anchors, {} seam feet",
            feet.len()
        );
        for foot in feet {
            // Its cut is the crossings, on the ground, and the corners on it, within the line.
            let off = depth(pose, foot.centroid);
            assert!(
                off.abs() <= line,
                "chunk {c}'s seam foot lies {off} m off the ground, past the line"
            );
        }
    }
    let mut born = 0;
    for (j, joint) in structure.joints.baked().iter().enumerate() {
        if let Side::Chunk(b) = joint.b {
            let sides = [structure.footing(joint.a), structure.footing(b)];
            if sides.contains(&Footing::Buried)
                && sides.iter().any(|f| matches!(f, Footing::Footed(_)))
            {
                assert!(
                    state.cracked[j] && state.separated[j],
                    "joint {j}, under the cut, is born parted"
                );
                born += 1;
            }
        }
    }
    assert!(born > 0, "the slope sets footed chunks on buried ones");
    assert_eq!(
        fracture::loose_groups(structure, state),
        Vec::<Vec<usize>>::new(),
        "every chunk of the sited house is joined to the ground"
    );

    let column = crate::construction::tests::rooted_column();
    let rooted = Breakage::sited(
        column.clone(),
        0,
        Site::Terrain(&grid, Isometry3d::IDENTITY),
    )
    .expect(FIXTURE_FOOTS);
    let structure = &rooted.live.structure;
    assert!(
        (structure.joints.iter()).any(|joint| matches!(joint.bond, Bond::AreaShare { .. })),
        "fixture: a root plate holds the base by its share of the footprint"
    );
    assert!(
        (structure.joints.iter())
            .filter(|joint| joint.b == Side::Ground)
            .all(|joint| matches!(structure.footing(joint.a), Footing::Footed(_))),
        "the slope foots the rooted base"
    );
    assert_eq!(
        structure.joints, column.structure.joints,
        "a root plate holds its chunk as baked, no seam foot beside it"
    );
    assert!(
        (0..structure.joints.len()).all(|j| usize::from(structure.wire(j)) == j),
        "the record numbers the rooted column's joints as its kind's"
    );
}

/// GROUND THE LAWS CANNOT TELL FROM LEVEL IS LEVEL (the game's environment destruction model). A
/// construction whose ground lies within the ground line of its grade at every corner of a chunk that
/// ground crosses shares its kind's structure, hulls and rest state; past the line at one such corner
/// it holds its own. Loading a map relies on it: a site of its own solves its rest state. Fixture:
/// a column whose top cube, a metre wide, the ground crosses, on planes lowered, raised and tilted to
/// either side of the line, turned and off the origin, where the grid's arithmetic rounds.
/// Mutants: footings compared for equality; one corner asked, or the pose's origin; the line doubled.
#[test]
fn a_site_level_within_the_ground_line_shares_its_kinds_rest_state() {
    let line = crate::avian_ext::narrow_phase::touching_distance();
    let kind = crate::construction::tests::column_construction_from(-2.6);
    assert!(
        matches!(kind.structure.footing(2), Footing::Footed(_)),
        "fixture: level ground crosses the top cube"
    );
    // The top cube's reach along the slope, turned 0.4 rad: half its diagonal's share.
    let turn = Quat::from_rotation_y(0.4);
    let reach = 0.5 * (0.4_f32.cos() + 0.4_f32.sin());
    let at = Vec3::new(13.37, 0.0, -7.77);
    for (rise, off, shares) in [
        (0.0, 0.0, true),
        (0.0, 0.9 * line, true),
        (0.0, -0.9 * line, true),
        (0.0, 1.1 * line, false),
        (0.0, -1.1 * line, false),
        (0.9 * line / reach, 0.0, true),
        (1.1 * line / reach, 0.0, false),
    ] {
        let grid = crate::construction::tests::planar_ground(rise);
        let pose = Isometry3d::new(at.with_y(rise * at.x + off), turn);
        let site = Site::Terrain(&grid, pose);
        let sited = Sited::new(kind.clone(), 0, site).expect(FIXTURE_FOOTS);
        assert_eq!(
            (
                Arc::ptr_eq(&sited.live.structure, &kind.structure),
                Arc::ptr_eq(&sited.live.parts, &kind.parts),
                Arc::ptr_eq(&sited.design, &kind.equilibrium)
            ),
            (shares, shares, shares),
            "ground rising {rise} m a metre, {off} m under grade"
        );
    }
}

/// NO BODY STARTS DEEPER THAN THE GROUND LINE (the game's environment destruction model). The part a
/// kind shares on level ground keeps a corner up to the line under grade; ground higher by less than
/// the line may still cover that corner by more, and is then not level. A chunk that breaks free there
/// would start deeper than a contact lets it rise unseen. Fixture: a prism the ground crosses, one of
/// its edges half the line under grade. A mutant that asks the difference from grade alone shares it.
#[test]
fn ground_that_buries_a_kept_corner_past_the_line_is_not_level() {
    let line = crate::avian_ext::narrow_phase::touching_distance();
    let profile = [
        (0.0, -0.5),
        (1.0, -0.5),
        (1.5, -0.5 * line),
        (1.0, 0.5),
        (0.0, 0.5),
    ];
    let corners = [0.0, 1.0].map(|z| profile.map(|(x, y)| Vec3::new(x, y, z)));
    let prism = [Block::hull(corners.concat()).expect("the prism is a closed solid")];
    let grid = crate::construction::tests::planar_ground(0.0);
    for (over_grade, level) in [(0.4 * line, true), (0.9 * line, false), (-0.9 * line, true)] {
        let pose = Isometry3d::from_translation(Vec3::new(13.0, -over_grade, -7.0));
        assert_eq!(
            Site::Terrain(&grid, pose).is_level(&prism),
            level,
            "ground {over_grade} m over grade"
        );
    }
}

/// Whether `piece` rests this step: asleep, or at rest by the rest law (`avian_ext::rest_test`).
fn rests(world: &World, piece: Entity) -> bool {
    use avian3d::dynamics::solver::solver_body::{SolverBodies, SolverBodyIndex};
    world.get::<Sleeping>(piece).is_some()
        || crate::avian_ext::rest_test::at_rest(
            (world.resource::<SolverBodies>())
                .get(*world.get::<SolverBodyIndex>(piece).unwrap())
                .expect("an awake body's solver index addresses its state"),
            world.get::<SleepThreshold>(piece).unwrap(),
            world.resource::<PhysicsLengthUnit>().0,
            *world.get::<ComputedMass>(piece).unwrap(),
            *world.get::<ComputedAngularInertia>(piece).unwrap(),
            *world.get::<Rotation>(piece).unwrap(),
        )
}

/// A JOINT UNDER THE CUT STILL TOUCHES (the game's environment destruction model). Born parted,
/// it holds nothing, but the soil holds both its sides: while both its chunks stand, a blast on the
/// footed chunk's top throws no scab off the face it shares with buried matter
/// ([`fracture::State::contacts`]); freed, the footed chunk touches nothing below. The scab law
/// relies on it. Fixture: the column 2.6 m down on level ground, its top cube footed on buried
/// ones; one patch straight down on that top, its peak twice the brick's dynamic tensile strength
/// 1 m behind (`σ = F / 2π r²`), its pulse half the ligament long (`λ = 2cJ / F`). Mutants: the
/// birth read as an open face; a contact kept past its chunk's departure.
#[test]
fn a_joint_under_the_cut_still_touches() {
    let kind = crate::construction::tests::column_construction_from(-2.6);
    let live = Live::new(&kind);
    let (buried, footed) = (1, 2);
    let under = (live.structure.joints.iter())
        .position(|joint| joint.a == buried && joint.b == Side::Chunk(footed))
        .expect("the column joins its middle cube to its top one");
    assert!(
        live.structure.under_cut(under),
        "fixture: the ground buries the middle cube and crosses the top one"
    );
    let material = kind.layout.materials[footed];
    let force = 4.0 * std::f32::consts::PI * material.loosening.strength;
    let hit = fracture::RayHit {
        at: Vec3::new(0.0, 0.4, 0.0),
        normal: Vec3::Y,
        impulse: Vec3::NEG_Y * force / (4.0 * material.loosening.wave),
        peak: Vec3::NEG_Y * force,
        pressure: material.compaction.strength,
        crushed: 0.0,
        depth: 0.0,
    };
    let scabs = |live: &Live| blast_loads(&kind, &[(footed, hit)], live).1;
    assert!(
        scabs(&live).is_empty(),
        "the buried cube backs the footed one's bottom face"
    );
    assert_eq!(
        scabs(&live.freed(&ChunkGroup::new(vec![footed]))).len(),
        1,
        "freed, the footed cube touches nothing below"
    );
}

/// A FREED FOOTED CHUNK IS ITS PART ABOVE THE GROUND (the game's environment destruction model).
/// A chunk the ground crosses leaves as its part over the ground: at its first step the body lies
/// in the terrain no deeper than the ground line its owner states, it holds the part's mass and
/// inertia, it carries its chunk a tick later, and with nothing to push it, it rests by the rest
/// law (`avian_ext::rest_test`) over its first second. Loose pieces and the terrain contact rely
/// on it. Fixture: the footed wall ([`crate::construction::tests::footed_wall`]) on the shipped
/// plugin, with the terrain's collider and no gravity; one seam-footed cell parted in place, so it
/// leaves with no launch. Mutants: the whole chunk's hull (born its lower part's depth in the
/// ground, and pushed out of it); the kind's mass.
#[test]
fn a_freed_footed_chunk_is_its_part_above_the_ground() {
    use bevy::ecs::system::RunSystemOnce;
    let (kind, grid, pose) = crate::construction::tests::footed_wall();
    let (mut app, root) = composed_at(false, &kind, pose, Site::Terrain(&grid, pose));
    let terrain = app
        .world_mut()
        .spawn((
            RigidBody::Static,
            Position(Vec3::ZERO),
            crate::terrain_grid::heightfield_collider(&grid, crate::terrain_grid::FIXTURE_FLOOR_M),
            crate::ground_types::GroundTypes::load_shipped().terrain_friction(),
            CollisionLayers::new([Layer::Terrain], LayerMask::ALL),
        ))
        .id();
    app.update();
    app.update();
    let (c, part) = {
        let live = &app.world().get::<Breakage>(root).unwrap().live;
        let (c, _) = (live.structure.seam_footed().next())
            .expect("the slope foots the upper course on seam feet");
        let slot = match live.structure.footing(c) {
            Footing::Footed(slot) => usize::from(slot),
            footing => panic!("a chunk with a seam foot is footed, not {footing:?}"),
        };
        (c, live.parts.occupied(slot).1)
    };
    {
        let mut owner = app.world_mut().get_mut::<Breakage>(root).unwrap();
        let state = &mut owner.live.state;
        for j in state.incident(c).to_vec() {
            state.cracked[j] = true;
            state.separated[j] = true;
        }
    }
    app.world_mut().resource_mut::<Queue>().0.push(RawDeposit {
        changed: vec![root],
        ..default()
    });
    app.update();
    let piece = {
        let world = app.world_mut();
        let mut pieces = world.query::<(Entity, &Piece)>();
        (pieces.iter(world))
            .find(|(_, piece)| piece.chunks == [c as u16])
            .map(|(entity, _)| entity)
            .expect("the deposit's update parts the cell as a piece of its own")
    };
    // The law stage runs after the physics step (`state::SimPhase`): the next is the piece's first.
    app.update();
    let first = app
        .world_mut()
        .run_system_once(move |collisions: Collisions| {
            (collisions.collisions_with(terrain))
                .filter(|pair| pair.body1 == Some(piece) || pair.body2 == Some(piece))
                .flat_map(|pair| pair.manifolds.iter().flat_map(|m| &m.points))
                .map(|point| point.penetration)
                .reduce(f32::max)
        })
        .unwrap()
        .expect("the terrain touches the piece at its first step");
    let line = crate::avian_ext::narrow_phase::touching_distance();
    assert!(
        first <= line,
        "the piece is born {first} m in the terrain, past the ground line {line} m"
    );
    let mut bodies = app
        .world_mut()
        .query::<(&ComputedMass, &ComputedAngularInertia)>();
    let (mass, inertia) = bodies.get(app.world(), piece).unwrap();
    // Resolution: relative 1e-5 exceeds f32 aggregation error.
    assert!(
        (mass.value() / part.mass - 1.0).abs() < 1e-5,
        "the piece's mass {} kg is its part's, {} kg",
        mass.value(),
        part.mass
    );
    let largest = |m: Mat3| {
        m.to_cols_array()
            .map(f32::abs)
            .into_iter()
            .fold(0.0, f32::max)
    };
    let expected = part.angular_inertia_tensor().to_mat3();
    // Resolution: relative 1e-3 exceeds the f32 rounding of the tensor Avian sums about the body's
    // centre.
    assert!(
        largest(inertia.tensor().to_mat3() - expected) < 1e-3 * largest(expected),
        "the piece's inertia is its part's"
    );
    app.update();
    let world = app.world_mut();
    let mut colliders = world.query::<(&ChunkCollider, &ChildOf)>();
    assert!(
        (colliders.iter(world))
            .any(|(chunk, parent)| usize::from(chunk.0) == c && parent.parent() == piece),
        "the piece carries its chunk a tick later"
    );
    for tick in 0..crate::sim_tick::seconds(1) {
        app.update();
        let world = app.world();
        let speed = world.get::<LinearVelocity>(piece).unwrap().0.length();
        assert!(
            rests(world, piece),
            "tick {tick}: the piece moves at {speed} m/s"
        );
    }
}

/// A REPLICA DERIVES A FOOTED DEPARTURE (the game's environment destruction model, ADR-0037).
/// The authority's entries reach a replica on the same site through its record in two updates, so
/// the second derivation starts from what the first left ([`Live::shape`]): the replica parts what
/// the authority parted and finds its fallen chunks, keeping the separations its site was born
/// with, and admits the piece at the authority's origin, the footed chunk's part's. An entry naming
/// a seam foot the replica's site did not build is a bug, which panics naming the construction and
/// the chunk. The view relies on it. Fixture: the footed wall
/// ([`crate::construction::tests::footed_wall`]), two seam-footed cells cut out in turn.
/// Mutants: wire and law index swapped in `Live::shape`; the record's vectors copied over the
/// derived state, which drops births; the origin from the asset's whole chunk.
#[test]
fn a_replica_derives_a_footed_departure() {
    let (kind, grid, pose) = crate::construction::tests::footed_wall();
    let site = Site::Terrain(&grid, pose);
    let (mut app, root) = composed_at(true, &kind, pose, site);
    let construction = app.world().get::<Breakage>(root).unwrap().construction;
    let mut authority = Breakage::sited(kind.clone(), construction, site).expect(FIXTURE_FOOTS);
    let structure = authority.live.structure.clone();
    let mut footed = structure.seam_footed();
    let (c, foot) = footed
        .next()
        .expect("the slope foots the upper course on seam feet");
    let (next, _) = footed.next().expect("fixture: two seam-footed cells");
    assert_ne!(
        foot,
        usize::from(structure.wire(foot)),
        "fixture: the foot's law and wire indices differ"
    );
    let tick = 9;
    let mut first = Vec::new();
    let fragments = bounded::cut(&mut authority, &ChunkGroup::new(vec![c]), tick, &mut first);
    let departures = bounded::depart(
        &authority,
        Transform::from_isometry(pose),
        fragments,
        tick,
        &ReusableColliders::Standing(BTreeMap::new()),
    );
    let mut second = Vec::new();
    bounded::cut(
        &mut authority,
        &ChunkGroup::new(vec![next]),
        tick + 1,
        &mut second,
    );
    assert!(
        first.contains(&Entry {
            construction,
            event: Event::Separate(RecordJoint(structure.wire(foot))),
            tick,
        }),
        "fixture: the first update parts the foot, which the second derivation reads back"
    );
    for entries in [&first, &second] {
        let mut record = app.world_mut().resource_mut::<Record>();
        record.entries.extend(entries.iter().copied());
        app.update();
    }
    let replica = app.world().get::<Breakage>(root).unwrap();
    let parted = |live: &Live| {
        let state = &live.state;
        (
            state.fate.clone(),
            state.cracked.clone(),
            state.separated.clone(),
        )
    };
    assert_eq!(
        parted(&replica.live),
        parted(&authority.live),
        "the replica's fates and parted joints are the authority's"
    );
    let born: Vec<usize> = (0..structure.joints.len())
        .filter(|&j| structure.under_cut(j))
        .collect();
    assert!(
        !born.is_empty(),
        "fixture: the cells stand on buried matter"
    );
    assert!(
        (born.iter()).all(|&j| replica.live.state.cracked[j] && replica.live.state.separated[j]),
        "the replica keeps the separations its site was born with"
    );
    assert_eq!(departures.len(), 1, "the cell leaves alone");
    let departure = &departures[0].departure;
    let piece = Piece {
        construction,
        chunks: departure.group.iter().map(|&c| c as u16).collect(),
        born: tick,
        retired: None,
    };
    let origin = piece
        .admitted(Some((Entity::PLACEHOLDER, replica)))
        .unwrap()
        .origin;
    // Resolution: f32 against f64 sums of one chunk's row.
    assert!(
        (origin - departure.launch.centroid).length() < 1e-5,
        "the replica admits the piece at {origin}, the authority launched it at {}",
        departure.launch.centroid
    );
    assert!(
        (origin - kind.layout.blocks[c].moments().1).length() > 0.01,
        "fixture: the part's centroid lies off its whole chunk's"
    );
    let level = Breakage::new(kind.clone(), construction);
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut shape = Shape::intact(&kind.layout);
        for entry in &first {
            shape.apply(entry.event, &kind.layout);
        }
        shape.derive_departures(&kind.layout, &level.live, construction)
    }))
    .expect_err("a record naming a seam foot its site did not build is a bug");
    let message = failure.downcast_ref::<String>().unwrap();
    assert!(
        message.contains(&format!("construction {construction}"))
            && message.contains(&format!("chunk {c}")),
        "{message}"
    );
}
