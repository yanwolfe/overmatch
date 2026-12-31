//! Pure-core fixtures for the §13 union field walk.
//!
//! Every test here feeds a synthetic hit list — no physics world, no Avian, no ECS. That is the
//! point: the §13.6 invariants are claims about the LAW, and a test that has to spawn a trimesh to
//! state one is testing the adapter instead. The trimesh/adapter half (winding recovery, hit-cap
//! exhaustion, real oriented meshes) belongs to slice 2.
//!
//! Distances are chosen from binary-exact values (multiples of 1/16, factors that are powers of
//! two) wherever a test asserts BYTE equality, so an assertion about seam invisibility is about the
//! law and not about the decimal literal it was written with.

use super::*;
use crate::ballistics::mechanism::{Limits, SolidShot, SolidShotState};
use crate::substances::REFERENCE_FACTOR;

// ---------------------------------------------------------------------------------------------
// Fixture helpers
// ---------------------------------------------------------------------------------------------

const AXIS: Vec3 = Vec3::Z;

fn volume(index: u32) -> Entity {
    Entity::from_raw_u32(index).expect("test entity index must be non-zero-invalid")
}

/// Synthetic collider identity. The bind gives every glb mesh primitive its own collider entity;
/// fixtures name them by a small index in the same space, offset so a primitive can never collide
/// with a volume id.
fn prim(index: u32) -> Entity {
    Entity::from_raw_u32(index + 1_000).expect("test entity index must be non-zero-invalid")
}

/// A plate crossing: `[enter, exit)` on one primitive's shell 0, faces square to the ray.
fn plate(vol: u32, primitive: u32, enter: f64, exit: f64) -> Vec<FaceHit> {
    shell_plate(vol, primitive, 0, enter, exit)
}

/// The same, on a NAMED shell of that primitive — §13.7's several closed islands in one object.
fn shell_plate(vol: u32, primitive: u32, shell: u32, enter: f64, exit: f64) -> Vec<FaceHit> {
    oblique_plate(vol, primitive, shell, enter, exit, -AXIS, AXIS)
}

/// A slab whose faces are tilted `front` — the OUTWARD normal of the face the ray meets first, so
/// `axis · front < 0`. The back face is `-front`, the flat-plate case.
fn slab(vol: u32, primitive: u32, enter: f64, exit: f64, front: Vec3) -> Vec<FaceHit> {
    let front = front.normalize();
    assert!(
        AXIS.dot(front) < 0.0,
        "a front face's outward normal leans against the ray"
    );
    oblique_plate(vol, primitive, 0, enter, exit, front, -front)
}

/// A plate crossing with authored face normals — the oblique/graze cases.
fn oblique_plate(
    vol: u32,
    primitive: u32,
    shell: u32,
    enter: f64,
    exit: f64,
    entry_normal: Vec3,
    exit_normal: Vec3,
) -> Vec<FaceHit> {
    vec![
        FaceHit {
            volume: volume(vol),
            primitive: prim(primitive),
            shell,
            contact: Contact::Face(primitive * 100 + shell * 10),
            triangle: primitive * 100 + shell * 10,
            t: enter,
            true_normal: entry_normal.normalize(),
            entering: AXIS.dot(entry_normal) < 0.0,
        },
        FaceHit {
            volume: volume(vol),
            primitive: prim(primitive),
            shell,
            contact: Contact::Face(primitive * 100 + shell * 10 + 1),
            triangle: primitive * 100 + shell * 10 + 1,
            t: exit,
            true_normal: exit_normal.normalize(),
            entering: AXIS.dot(exit_normal) < 0.0,
        },
    ]
}

fn corridor(length: f32, hits: Vec<FaceHit>) -> RayCorridor {
    RayCorridor {
        anchor: Vec3::ZERO,
        origin: Vec3::ZERO,
        axis: AXIS,
        length,
        initial_presence: Vec::new(),
        hits,
    }
}

/// Fixture volumes of one factor are one substance ([`VolumeMaterial::fixture`]).
fn table(entries: &[(u32, f32)]) -> VolumeTable {
    VolumeTable::new(
        entries
            .iter()
            .map(|(v, f)| (volume(*v), VolumeMaterial::fixture(*f))),
    )
}

fn walk(corridor: &RayCorridor, volumes: &VolumeTable) -> RayWalk {
    walk_ray(0, corridor, volumes, &WalkLaws::default()).expect("fixture must resolve")
}

/// A `k = 1` disc: the fragment degeneracy (§13.5 — a fragment is a shell with r → 0).
fn point_disc(length: f32, sample: SampleCorridor) -> DiscCorridor {
    DiscCorridor {
        anchor: Vec3::ZERO,
        origin: Vec3::ZERO,
        axis: AXIS,
        length,
        radius: 0.0,
        frame: DiscFrame {
            u: Vec3::X,
            v: Vec3::Y,
        },
        samples: vec![sample],
    }
}

fn sample(offset: Vec3, hits: Vec<FaceHit>) -> SampleCorridor {
    SampleCorridor {
        offset,
        initial_presence: Vec::new(),
        hits,
    }
}

/// A planar slab defined GEOMETRICALLY rather than by `t` values.
///
/// The staged tests need fixtures a ray can be asked about from any origin: each sample of an
/// oblique plate meets it at its own place, and so does a disc resumed behind it.
#[derive(Clone, Copy)]
struct Slab {
    vol: u32,
    primitive: u32,
    /// A point on the FRONT face (the one facing the shooter).
    front: Vec3,
    /// Outward normal of the front face; `AXIS · normal < 0`.
    normal: Vec3,
    /// Measured along the normal, face to face.
    thickness: f32,
}

impl Slab {
    /// The slab whose front face crosses the reference axis at `t` and which presents `chord` metres
    /// of line-of-sight to a ray travelling along `AXIS`.
    fn at(vol: u32, primitive: u32, t: f32, normal: Vec3, chord: f32) -> Self {
        let normal = normal.normalize();
        assert!(AXIS.dot(normal) < 0.0, "a front face leans against the ray");
        Self {
            vol,
            primitive,
            front: AXIS * t,
            normal,
            thickness: chord * AXIS.dot(normal).abs(),
        }
    }

    fn key(&self) -> ShellKey {
        ShellKey {
            volume: volume(self.vol),
            primitive: prim(self.primitive),
            shell: 0,
        }
    }

    /// The face hits this slab presents to one ray.
    ///
    /// `seeded` is what a real adapter knows too: whether this ray was declared to START inside this
    /// primitive. If it was, a face behind the origin is the entry the seed already accounts for and
    /// is dropped; if it was not, a face a rounding-hair behind the origin is the face the ray is
    /// sitting ON and is clamped to `t = 0`, where the corridor processes it. The two rules are
    /// complements, so the entry is counted exactly once however the f32 falls.
    fn hits(&self, origin: Vec3, axis: Vec3, length: f32, seeded: bool) -> Vec<FaceHit> {
        let n = self.normal;
        let denominator = axis.dot(n);
        let front = (self.front - origin).dot(n) / denominator;
        let back = (self.front - n * self.thickness - origin).dot(n) / denominator;
        let (enter, exit) = if denominator < 0.0 {
            ((front, n), (back, -n))
        } else {
            ((back, -n), (front, n))
        };
        [(enter, 0u32, true), (exit, 1u32, false)]
            .into_iter()
            .filter_map(|((t, true_normal), face, entering)| {
                let t = if t < 0.0 {
                    if seeded {
                        return None;
                    }
                    0.0
                } else {
                    t
                };
                (t < length).then_some(FaceHit {
                    volume: volume(self.vol),
                    primitive: prim(self.primitive),
                    shell: 0,
                    contact: Contact::Face(self.primitive * 100 + face),
                    triangle: self.primitive * 100 + face,
                    t: t as f64,
                    true_normal,
                    entering,
                })
            })
            .collect()
    }
}

/// The ENTRANCE disc: k parallel rays from open air along `AXIS`.
fn entrance_disc(slabs: &[Slab], length: f32) -> DiscCorridor {
    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    disc_along(Vec3::ZERO, AXIS, frame, 0.044, length, slabs, |_| true)
}

/// The transit `request` asks for, when its entrance was [`entrance_disc`] over `slabs`.
fn transit_disc(request: &TransitRequest, slabs: &[Slab], length: f32) -> DiscCorridor {
    request.cut(entrance_disc(slabs, request.reach(length)), length)
}

/// The disc resumed `from` metres into `transit`, each sample from its own entry in `seeds` (its
/// offset and what it is inside), meeting `slabs`.
fn resumed_disc(
    transit: &DiscWalk,
    from: f32,
    seeds: &[SampleSeed],
    length: f32,
    slabs: &[Slab],
) -> DiscCorridor {
    let origin = transit.origin + transit.axis * from;
    DiscCorridor {
        anchor: transit.anchor,
        origin,
        axis: transit.axis,
        length,
        radius: transit.radius,
        frame: transit.frame,
        samples: seeds
            .iter()
            .map(|seed| SampleCorridor {
                offset: seed.offset,
                initial_presence: seed.inside.clone(),
                hits: slabs
                    .iter()
                    .flat_map(|slab| {
                        slab.hits(
                            origin + seed.offset,
                            transit.axis,
                            length,
                            seed.inside.contains(&slab.key()),
                        )
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn disc_along(
    origin: Vec3,
    axis: Vec3,
    frame: DiscFrame,
    radius: f32,
    length: f32,
    slabs: &[Slab],
    covered: impl Fn(usize) -> bool,
) -> DiscCorridor {
    let offsets = disc_offsets(&frame, radius, DEFAULT_RING);
    let samples = offsets
        .iter()
        .enumerate()
        .map(|(index, offset)| SampleCorridor {
            offset: *offset,
            initial_presence: Vec::new(),
            hits: if covered(index) {
                slabs
                    .iter()
                    .flat_map(|slab| slab.hits(origin + *offset, axis, length, false))
                    .collect()
            } else {
                Vec::new()
            },
        })
        .collect();
    DiscCorridor {
        anchor: Vec3::ZERO,
        origin,
        axis,
        length,
        radius,
        frame,
        samples,
    }
}

// ---------------------------------------------------------------------------------------------
// Topology reduction and pairing
// ---------------------------------------------------------------------------------------------

/// A corridor whose origin lies inside a plate charges the REMAINING chord — declared, not inferred
/// — so starting inside steel grants no free crossing, and the presence carries that chord too.
#[test]
fn starting_inside_with_declared_presence_charges_the_partial_chord() {
    let volumes = table(&[(1, 1000.0)]);
    let key = ShellKey {
        volume: volume(1),
        primitive: prim(0),
        shell: 0,
    };
    let mut corridor = corridor(
        4.0,
        vec![FaceHit {
            volume: volume(1),
            primitive: prim(0),
            shell: 0,
            contact: Contact::Face(0),
            triangle: 0,
            t: 0.25,
            true_normal: AXIS,
            entering: false,
        }],
    );
    corridor.initial_presence = vec![key];
    let result = walk(&corridor, &volumes);
    assert_eq!(result.cost, 250.0);
    assert_eq!(result.runs.len(), 1);
    assert_eq!(result.runs[0].start, 0.0);
    assert_eq!(result.presence[0].chord, 0.25);
}

/// A declared presence is handed on at EVERY hand-off, the corridor origin included.
///
/// A resumed corridor that begins inside a shell reads that crossing's entrance plane at its own
/// origin, so the transit seed is read at `t ≈ 0`. The shell's entry was the seed's, behind that
/// origin; reading it as "on the plane" leaves the transit unseeded, its entry face already behind
/// it, and the shell's exit with nothing open.
#[test]
fn declared_presence_is_seeded_at_the_corridor_origin() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let key = ShellKey {
        volume: volume(1),
        primitive: prim(0),
        shell: 0,
    };
    let mut corridor = corridor(
        4.0,
        vec![FaceHit {
            volume: volume(1),
            primitive: prim(0),
            shell: 0,
            contact: Contact::Face(0),
            triangle: 0,
            t: 0.25,
            true_normal: AXIS,
            entering: false,
        }],
    );
    corridor.initial_presence = vec![key];
    let walked = walk(&corridor, &volumes);
    for t in [-0.0, 0.0, 1.0e-9, 0.1] {
        assert_eq!(walked.inside_at(t, &laws), vec![key], "seeded at {t}");
    }
    assert!(
        walked.inside_at(0.25, &laws).is_empty(),
        "and outside at its exit"
    );
}

/// The same hit list WITHOUT the declaration is an error, never inferred topology. "The first hit is
/// an exit, so we must have started inside" is exactly how a dropped entry face becomes free armour.
/// An exit with nothing open is this error wherever it falls; depth counting never clamps at zero.
#[test]
fn starting_inside_without_declared_presence_is_a_structured_error() {
    let volumes = table(&[(1, 1000.0)]);
    let corridor = corridor(
        4.0,
        vec![FaceHit {
            volume: volume(1),
            primitive: prim(0),
            shell: 0,
            contact: Contact::Face(7),
            triangle: 7,
            t: 0.25,
            true_normal: AXIS,
            entering: false,
        }],
    );
    match walk_ray(3, &corridor, &volumes, &WalkLaws::default()) {
        Err(WalkError::UnexpectedExit {
            sample,
            key,
            triangles,
            ..
        }) => {
            assert_eq!(sample, 3);
            assert_eq!(key.volume, volume(1));
            assert_eq!(triangles, vec![7]);
        }
        other => panic!("expected UnexpectedExit, got {other:?}"),
    }
}

/// A corridor that runs out with material still open must say so. It must NOT synthesize the exit,
/// which would charge a chord the geometry never claimed; extending the corridor completes it.
#[test]
fn a_corridor_ending_inside_errors_and_extending_it_completes() {
    let volumes = table(&[(1, 1000.0)]);
    let hits = plate(1, 0, 0.25, 1.5);
    match walk_ray(
        0,
        &corridor(1.0, hits.clone()),
        &volumes,
        &WalkLaws::default(),
    ) {
        Err(WalkError::IncompleteCorridor { open, length, .. }) => {
            assert_eq!(open.len(), 1);
            assert_eq!(length, 1.0);
        }
        other => panic!("expected IncompleteCorridor, got {other:?}"),
    }
    let completed = walk(&corridor(4.0, hits), &volumes);
    assert_eq!(completed.cost, 1250.0);
}

/// The corridor is half-open, `[0, length)`, so a boundary sitting exactly on the end belongs to the
/// NEXT corridor and is processed exactly once. Here that leaves the plate open — which is the
/// honest report, not a silent free exit.
#[test]
fn a_boundary_exactly_at_the_corridor_end_belongs_to_the_next_corridor() {
    let volumes = table(&[(1, 1000.0)]);
    let hits = plate(1, 0, 0.5, 2.0);
    assert!(matches!(
        walk_ray(
            0,
            &corridor(2.0, hits.clone()),
            &volumes,
            &WalkLaws::default()
        ),
        Err(WalkError::IncompleteCorridor { .. })
    ));
    let result = walk(&corridor(2.0 + 1.0e-3, hits), &volumes);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|event| event.kind == BoundaryKind::Exit)
            .count(),
        1
    );
}

/// One entity, two DISJOINT islands: two presence intervals, two runs, both charged.
#[test]
fn one_entity_with_two_disjoint_primitives_yields_two_runs() {
    let volumes = table(&[(1, 1000.0)]);
    let mut hits = plate(1, 0, 0.25, 0.5);
    hits.extend(plate(1, 1, 1.0, 1.25));
    let result = walk(&corridor(4.0, hits), &volumes);
    assert_eq!(result.runs.len(), 2);
    assert_eq!(result.cost, 500.0);
    assert_eq!(result.presence.len(), 1);
    assert_eq!(result.presence[0].chord, 0.5);
}

/// One entity, two INTERPENETRATING islands (`E,E,X,X`). Entity-level parity would read the overlap
/// as absent; per-primitive presence unioned per entity charges it once and deposits once.
#[test]
fn one_entity_with_interpenetrating_primitives_unions_to_a_single_presence() {
    let volumes = table(&[(1, 1000.0)]);
    let mut hits = plate(1, 0, 0.25, 0.75);
    hits.extend(plate(1, 1, 0.5, 1.0));
    let result = walk(&corridor(4.0, hits), &volumes);
    assert_eq!(result.runs.len(), 1);
    assert_eq!(result.cost, 750.0);
    assert_eq!(result.presence.len(), 1);
    // The union, not the sum: 0.75 m, not 0.5 + 0.5.
    assert_eq!(result.presence[0].chord, 0.75);
}

/// Two DIFFERENT shells entering on one plane are not one crossing — their exits differ, and
/// over-deduplicating them would lose the deeper one entirely.
#[test]
fn two_shells_on_one_entry_plane_stay_distinct() {
    let volumes = table(&[(1, 1000.0), (2, 200.0)]);
    let mut hits = plate(1, 0, 0.5, 0.75);
    hits.extend(plate(2, 0, 0.5, 1.5));
    let result = walk(&corridor(4.0, hits), &volumes);
    assert_eq!(result.runs.len(), 1);
    // max(1000, 200) over [0.5, 0.75) then 200 over [0.75, 1.5).
    assert_eq!(result.cost, 0.25 * 1000.0 + 0.75 * 200.0);
    assert_eq!(result.presence.len(), 2);
}

/// The game's damage model reads factors validated at load. Invalid fixture construction must
/// panic rather than let a poisoned factor enter the field relied on by every mechanism.
#[test]
fn invalid_material_construction_panics() {
    for bad in [f32::NAN, f32::INFINITY, -1.0] {
        assert!(
            std::panic::catch_unwind(|| VolumeTable::new([(
                volume(1),
                VolumeMaterial::fixture(bad)
            )]))
            .is_err()
        );
    }
}

/// The game's damage model relies on one factor per registry identity and one row per volume;
/// an adapter that violates either invariant panics before integration.
#[test]
fn a_substance_has_one_factor_and_a_volume_one_entry() {
    let steel = VolumeMaterial::fixture(1000.0);
    let conflicting = VolumeMaterial {
        factor: 2000.0,
        ..steel
    };
    assert!(
        std::panic::catch_unwind(|| VolumeTable::new([
            (volume(1), steel),
            (volume(2), conflicting)
        ]))
        .is_err()
    );
    assert!(
        std::panic::catch_unwind(|| VolumeTable::new([(volume(1), steel), (volume(1), steel)]))
            .is_err()
    );
    assert_eq!(
        VolumeTable::new([(volume(1), steel), (volume(2), steel)])
            .entries()
            .count(),
        2
    );
}

/// The game's damage model cannot turn a walk contradiction into a stopped round. The live
/// adapter's fatal boundary must panic with the shell-alternation invariant, in every build.
#[test]
#[should_panic(expected = "certified closed shells alternate along a line")]
fn a_walk_contradiction_panics_at_the_gameplay_boundary() {
    let volumes = table(&[(1, 1000.0)]);
    walk_ray(
        0,
        &corridor(2.0, vec![plate(1, 1, 0.5, 1.0)[1]]),
        &volumes,
        &WalkLaws::default(),
    )
    .unwrap_or_else(|error| error.panic());
}

/// The game's damage model validates parameters before clipping. NaN/inf must not disappear
/// from the half-open hit list and make malformed geometry look like open air to the authority.
#[test]
fn malformed_corridors_cannot_become_open_air() {
    let volumes = table(&[(1, 1000.0)]);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let hits = plate(1, 1, bad, bad);
        assert!(matches!(
            walk_ray(
                0,
                &corridor(2.0, hits.clone()),
                &volumes,
                &WalkLaws::default()
            ),
            Err(WalkError::BadCorridor { .. })
        ));
        assert!(matches!(
            witness_spans(0, 2.0, &hits),
            Err(WalkError::BadCorridor { .. })
        ));
    }
    let mut bad_axis = corridor(2.0, Vec::new());
    bad_axis.axis = Vec3::splat(f32::NAN);
    assert!(matches!(
        walk_ray(0, &bad_axis, &volumes, &WalkLaws::default()),
        Err(WalkError::BadCorridor { .. })
    ));
}

/// A hit naming a volume with no factor is a bind gap, and a bind gap must not resolve to a default.
#[test]
fn an_unbound_volume_is_an_error_not_a_default_factor() {
    let volumes = table(&[(1, 1000.0)]);
    let hits = plate(2, 0, 0.5, 1.0);
    assert!(matches!(
        walk_ray(0, &corridor(4.0, hits), &volumes, &WalkLaws::default()),
        Err(WalkError::UnknownVolume { .. })
    ));
}

// ---------------------------------------------------------------------------------------------
// §13.6 — the machine-checkable invariants
// ---------------------------------------------------------------------------------------------

/// ORDER INDEPENDENCE: authoring order cannot matter. Permuting the hit list must produce a
/// bit-identical result, not merely a close one.
#[test]
fn permuting_the_input_is_byte_identical() {
    let volumes = table(&[(1, 1000.0), (2, 900.0), (3, 10.0)]);
    let mut hits = plate(1, 0, 0.125, 0.375);
    hits.extend(plate(2, 0, 0.375, 0.5));
    hits.extend(plate(3, 0, 0.25, 0.625));
    hits.extend(plate(1, 1, 0.75, 0.875));
    let reference = walk(&corridor(2.0, hits.clone()), &volumes);

    // Every rotation of the list, plus its reverse — enough to break any incidental dependence on
    // arrival order without a random generator inside a deterministic test.
    for shift in 0..hits.len() {
        let mut permuted = hits.clone();
        permuted.rotate_left(shift);
        let result = walk(&corridor(2.0, permuted.clone()), &volumes);
        assert_eq!(result.cost.to_bits(), reference.cost.to_bits());
        assert_eq!(result, reference);
        permuted.reverse();
        let result = walk(&corridor(2.0, permuted), &volumes);
        assert_eq!(result, reference);
    }
}

// ---------------------------------------------------------------------------------------------
// §13.4 — ε-weld
// ---------------------------------------------------------------------------------------------

/// A micro-gap merges event topology — one entrance, one exit — and charges no gap.
#[test]
fn a_micro_gap_welds_event_topology_and_charges_nothing_for_the_void() {
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let mut hits = plate(1, 0, 0.25, 0.35);
    hits.extend(plate(2, 0, 0.3505, 0.45));
    let result = walk(&corridor(2.0, hits), &volumes);
    assert_eq!(result.runs.len(), 1);
    assert_eq!(result.runs[0].joints, 1);
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| e.kind == BoundaryKind::Entrance)
            .count(),
        1
    );
    assert_eq!(
        result
            .events
            .iter()
            .filter(|e| e.kind == BoundaryKind::Exit)
            .count(),
        1
    );
    // Material only: 0.1 + 0.0995 metres, never the 0.5 mm void.
    let expected = (0.1f64 + 0.099_500_000_000_000_1) * 1000.0;
    assert!(
        (result.cost as f64 - expected).abs() < 0.02,
        "{}",
        result.cost
    );

    // At the smallest scale the corridor can express: an abutment jittered by one ULP, either way
    // (one void, one overlap), is one run with one entrance and one exit. A plate ending one ULP
    // short really does end short, so the cost moves by no more than the void it opened. Binary
    // factors and coordinates keep the arithmetic exact at that scale.
    let binary = table(&[(1, 1024.0), (2, 1024.0)]);
    let seam = 0.125f32;
    let single = walk(&corridor(1.0, plate(1, 0, 0.0625, 0.1875)), &binary);
    let void = seam - f32::from_bits(seam.to_bits() - 1);
    for jitter in [
        f32::from_bits(seam.to_bits() - 1),
        seam,
        f32::from_bits(seam.to_bits() + 1),
    ] {
        let mut hits = plate(1, 0, 0.0625, jitter as f64);
        hits.extend(plate(2, 0, seam as f64, 0.1875));
        let result = walk(&corridor(1.0, hits), &binary);
        assert_eq!(result.runs.len(), 1, "jitter {jitter:?} split the crossing");
        assert_eq!(
            result
                .events
                .iter()
                .map(|event| event.kind)
                .collect::<Vec<_>>(),
            vec![BoundaryKind::Entrance, BoundaryKind::Exit],
            "jitter {jitter:?} grew an event out of a seam",
        );
        assert!(
            (single.cost - result.cost).abs() <= 1024.0 * void,
            "jitter {jitter:?} moved the cost by more than the void it opened: {} vs {}",
            result.cost,
            single.cost,
        );
    }
}

/// The weld is measured PERPENDICULAR, not along the ray (§13.4). The same along-ray gap welds at
/// grazing exit and does not weld square-on — else grazing incidence un-welds exactly where a
/// micro-gap matters most.
#[test]
fn the_weld_is_measured_perpendicular_not_along_the_ray() {
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let gap = 3.0e-3;

    // Square-on: gap_perp = gap_along = 3 mm > 2 mm.
    let mut square = plate(1, 0, 0.25, 0.35);
    square.extend(plate(2, 0, 0.35 + gap, 0.45));
    assert_eq!(walk(&corridor(2.0, square), &volumes).runs.len(), 2);

    // Grazing: faces tilted ~78° off the ray, so |axis·n| ≈ 0.2 and the same along-ray gap is
    // 0.6 mm perpendicular.
    let tilt = Vec3::new(0.0, 0.98, 0.2);
    let mut grazing = oblique_plate(1, 0, 0, 0.25, 0.35, -tilt, tilt);
    grazing.extend(oblique_plate(2, 0, 0, 0.35 + gap, 0.45, -tilt, tilt));
    let welded = walk(&corridor(2.0, grazing), &volumes);
    assert_eq!(welded.runs.len(), 1);
    assert_eq!(welded.runs[0].joints, 1);
}

/// Chained welds are transitive but CAPPED: A~B~C only while the voids they delete still sum to a
/// micro-gap. Without the cap a picket fence collapses into one run with one terminal spall budget.
#[test]
fn chained_welds_are_capped_by_the_run_gap_budget() {
    let volumes = table(&[(1, 1000.0), (2, 1000.0), (3, 1000.0)]);

    // Three 0.5 mm voids: 1.5 mm total, inside the 2 mm budget → one run.
    let mut tight = plate(1, 0, 0.2, 0.3);
    tight.extend(plate(2, 0, 0.3005, 0.4));
    tight.extend(plate(3, 0, 0.4005, 0.5));
    assert_eq!(walk(&corridor(2.0, tight), &volumes).runs.len(), 1);

    // Three 1.5 mm voids: each welds alone, but 3 mm cumulative exceeds the budget → the chain
    // breaks rather than swallowing the fence.
    let mut loose = plate(1, 0, 0.2, 0.3);
    loose.extend(plate(2, 0, 0.3015, 0.4));
    loose.extend(plate(3, 0, 0.4015, 0.5));
    let result = walk(&corridor(2.0, loose), &volumes);
    assert_eq!(result.runs.len(), 2);
    assert_eq!(result.runs[0].joints, 1);
    assert_eq!(result.runs[1].joints, 0);
}

/// The game's damage model reads a welded crossing's summed factor-weighted thickness.
/// Mutant: treating either member as the whole contact changes the pressure decision.
#[test]
fn welded_contact_reads_the_summed_factor_weighted_thickness() {
    let volumes = table(&[(1, 1000.0), (2, 900.0)]);
    // Fixture: two factors across a void; the void contributes no material.
    let mut hits = plate(1, 0, 0.5, 0.53);
    hits.extend(plate(2, 0, 0.5305, 0.5605));
    let disc = point_disc(2.0, sample(Vec3::ZERO, hits));
    let walked = walk_disc(&disc, &volumes, &WalkLaws::default()).unwrap();
    match begin(&walked, &AP_88, &WalkLaws::default()).unwrap() {
        Begin::Transit(request) => {
            // 30 mm × 1000 + 30 mm × 900 = 57 reference-mm, so 57 mm steel-equivalent — the
            // summed run, not either half.
            assert!(
                (request.entrance.steel_equivalent - 0.057).abs() < 1.0e-4,
                "{}",
                request.entrance.steel_equivalent
            );
        }
        other => panic!("expected Transit, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------
// §13.5 — the disc
// ---------------------------------------------------------------------------------------------

/// A flat plate met mid-face by the whole disc resolves to the point-sample answer: k rays that all
/// see the same slab aggregate back to one crossing at full coverage.
#[test]
fn a_flat_plate_disc_equals_the_point_sample() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let single = walk(&corridor(2.0, plate(1, 0, 0.5, 0.6)), &volumes);

    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    let samples = disc_offsets(&frame, 0.044, DEFAULT_RING)
        .into_iter()
        .map(|offset| sample(offset, plate(1, 0, 0.5, 0.6)))
        .collect();
    let walked = walk_disc(
        &DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 2.0,
            radius: 0.044,
            frame,
            samples,
        },
        &volumes,
        &laws,
    )
    .unwrap();

    assert_eq!(walked.events.len(), 1, "one slab is one crossing");
    let event = &walked.events[0];
    assert_eq!(event.coverage, 1.0);
    assert!((event.cost - single.cost).abs() < 1.0e-2, "{}", event.cost);
    assert!((event.entry_normal - -AXIS).length() < 1.0e-5);
}

/// A watertight CONCAVE primitive — the two arms of a bracket, 400 mm apart — is one mesh crossed
/// at two genuinely separate places. Sharing a primitive says the samples met the same BODY; it
/// must not be mistaken for meeting the same CROSSING, or two events collapse into one: one
/// entrance law instead of two, one summed contact thickness, and one exit where there are two.
#[test]
fn a_concave_primitive_crossed_twice_stays_two_events() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let frame = DiscFrame {
        u: Vec3::X,
        v: Vec3::Y,
    };
    let walked = walk_disc(
        &DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 2.0,
            radius: 0.02,
            frame,
            samples: vec![
                sample(Vec3::ZERO, plate(1, 0, 0.2, 0.3)),
                sample(Vec3::X * 0.02, plate(1, 0, 0.7, 0.8)),
            ],
        },
        &volumes,
        &laws,
    )
    .unwrap();

    assert_eq!(walked.events.len(), 2, "400 mm apart is not one crossing");
    for event in &walked.events {
        assert_eq!(event.coverage, 0.5, "each arm is met by one sample of two");
        assert!((event.cost - 50.0).abs() < 0.1, "{}", event.cost);
    }
    assert!(walked.events[0].end < walked.events[1].start);
}

/// Sharing a primitive is not a merge licence, and neither is "within the weld LOOKAHEAD".
///
/// The two arms of one bracket, 40 mm of air apart, are the same mesh and comfortably inside the
/// 50 mm lookahead — and they are still two crossings. The lookahead bounds where a weld may be
/// LOOKED for; only a weld-CLASS void (one §13.4 would actually have deleted) makes two runs one.
#[test]
fn a_weld_lookahead_sized_gap_is_not_a_merge_licence() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let walked = walk_disc(
        &DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 2.0,
            radius: 0.02,
            frame: DiscFrame {
                u: Vec3::X,
                v: Vec3::Y,
            },
            samples: vec![
                sample(Vec3::ZERO, plate(1, 0, 0.20, 0.30)),
                sample(Vec3::X * 0.02, plate(1, 0, 0.34, 0.44)),
            ],
        },
        &volumes,
        &laws,
    )
    .unwrap();

    // 40 mm of air: inside the lookahead, twenty times the weld tolerance.
    assert!(0.04 < laws.weld_max_lookahead);
    assert!(0.04 > laws.weld_perp);
    assert_eq!(walked.events.len(), 2, "40 mm of air is not one crossing");
    for event in &walked.events {
        assert_eq!(event.coverage, 0.5);
    }
}

/// The coplanar branch is bounded longitudinally too — by where ONE surface would have put things.
///
/// At grazing incidence two runs far apart ALONG THE RAY can sit within a couple of millimetres of
/// one plane, and the plane test alone says "one surface" and means it. What bounds it is neither a
/// constant nor a worst-case reach: it is the RESIDUAL between where sample `b`'s run starts and
/// where the shared surface predicts it, `−(d·n̄)/(axis·n̄)` for that pair's own lateral offset.
///
/// So the fixture states the bound from both sides at ONE incidence, with the perpendicular reading
/// held inside tolerance throughout — the longitudinal conjunct is the only thing under test — and
/// both arms are placed by the RESIDUAL, not by a reach. The previous form of this test derived its
/// arms from the implementation's capped reach, which is how it inherited that cap's half-scale
/// error; a fixture must not take its expected values from the code it is checking.
///
/// The original 80 mm-at-87° assertion is restored as the far arm, because under the residual
/// relation it is true again: those two runs are 40 mm from where one plane would put them.
#[test]
fn the_coplanar_branch_is_bounded_by_where_one_surface_would_put_things() {
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let laws = WalkLaws::default();
    let normal = Vec3::new(0.0, 0.999, -0.045).normalize();
    let radius = 0.02f32;
    let near = 0.20f32;
    let near_end = 0.25f32;

    // What ONE plane predicts for a pair whose lateral offset is `d`, written out here rather than
    // read from the implementation — a fixture must not take its expected values from the code it is
    // checking, which is how the previous form of this test inherited a mis-scaled cap.
    let secant = (1.0 / AXIS.dot(normal).abs()).min(laws.event_secant_cap);
    let sign = if AXIS.dot(normal) < 0.0 { -1.0 } else { 1.0 };
    let predicted = |d: Vec3| -d.dot(normal) * secant * sign;

    // BOTH arms sit the SAME distance apart along the ray — 130 mm, five times the near run's whole
    // length — and differ only in how far off the shared plane the far one is. That is the point:
    // longitudinal distance is not the question, and a bound written in it cannot ask the right one.
    let far = 0.33f32;
    // Lateral offset solved so the two entry points land `perpendicular` apart along the shared
    // normal. At this incidence `cos ≈ 0.045`, so the plane tolerance alone would buy 44 mm of
    // along-ray slack — the runaway the residual exists to bound.
    let offset_for = |perpendicular: f32| {
        Vec3::new(
            0.0,
            ((near - far) * normal.z - perpendicular) / normal.y,
            0.0,
        )
    };
    let events_at = |perpendicular: f32| {
        let offset = offset_for(perpendicular);
        let separation = ((AXIS * near) - (offset + AXIS * far)).dot(normal).abs();
        assert!(
            separation < laws.event_plane_tolerance,
            "BOTH arms are coplanar within tolerance, or this tests the wrong conjunct: {separation}"
        );
        assert!(
            offset.length() <= radius,
            "and the offset must be a sample this disc actually has, got {}",
            offset.length()
        );
        walk_disc(
            &DiscCorridor {
                anchor: Vec3::ZERO,
                origin: Vec3::ZERO,
                axis: AXIS,
                length: 2.0,
                radius,
                frame: DiscFrame {
                    u: Vec3::X,
                    v: Vec3::Y,
                },
                samples: vec![
                    sample(
                        Vec3::ZERO,
                        oblique_plate(1, 0, 0, near as f64, near_end as f64, normal, -normal),
                    ),
                    sample(
                        offset,
                        oblique_plate(2, 0, 0, far as f64, (far + 0.05) as f64, normal, -normal),
                    ),
                ],
            },
            &volumes,
            &laws,
        )
        .unwrap()
        .events
        .len()
    };
    let residual_at = |perpendicular: f32| (far - near) - predicted(offset_for(perpendicular));

    assert!(
        far - near_end > 0.05,
        "the runs really are far apart along the ray: {} m",
        far - near_end,
    );

    // WHERE ONE SURFACE WOULD PUT IT.
    let on_surface = 0.00015_f32;
    assert!(
        residual_at(on_surface).abs() <= laws.event_residual_tolerance,
        "the near arm must sit where one plane would put it, got residual {}",
        residual_at(on_surface),
    );
    assert_eq!(
        events_at(on_surface),
        1,
        "130 mm apart and still one surface, because that is where one plane puts them",
    );

    // AND WHERE IT WOULD NOT — the original 80 mm-at-87° assertion, now true for the right reason:
    // 1.8 mm off the plane is 40 mm off along the ray, and the plane test alone would believe it.
    let displaced = 0.0018_f32;
    assert!(
        residual_at(displaced).abs() > laws.event_residual_tolerance,
        "the far arm must be off the shared surface, got residual {}",
        residual_at(displaced),
    );
    assert_eq!(
        events_at(displaced),
        2,
        "{} m from where one plane would put it, the plane test alone must not merge them",
        residual_at(displaced).abs(),
    );
}

/// The other half of the same rule: the SAME primitive crossed by two samples at overlapping
/// depths is one crossing. Concavity must not shatter an ordinary hit.
#[test]
fn a_concave_primitive_crossed_together_stays_one_event() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    // Deliberately NOT coplanar entry faces (a curved cast surface), so only the shared-primitive
    // branch can associate them.
    let a = slab(1, 0, 0.2, 0.3, Vec3::new(0.0, 0.7, -0.7));
    let b = slab(1, 0, 0.22, 0.32, Vec3::new(0.0, -0.7, -0.7));
    let walked = walk_disc(
        &DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 2.0,
            radius: 0.02,
            frame: DiscFrame {
                u: Vec3::X,
                v: Vec3::Y,
            },
            samples: vec![sample(Vec3::ZERO, a), sample(Vec3::X * 0.02, b)],
        },
        &volumes,
        &laws,
    )
    .unwrap();
    assert_eq!(walked.events.len(), 1);
    assert_eq!(walked.events[0].coverage, 1.0);
}

/// A half-covered disc engages half the world: `η ≈ 0.5` and half the cost. Armor-zone boundaries
/// grade over one caliber (§13.5's accepted cost), rather than snapping at a sharp line. The axis
/// alone is one sample of `k`, and reports exactly that.
#[test]
fn a_half_covered_disc_gives_half_coverage_and_half_cost() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    let offsets = disc_offsets(&frame, 0.044, DEFAULT_RING);
    let k = offsets.len();
    // (the fraction of samples that met the plate, the event's coverage, the event's cost)
    let engage = |meets: &dyn Fn(usize, Vec3) -> bool| {
        let samples: Vec<SampleCorridor> = offsets
            .iter()
            .enumerate()
            .map(|(index, offset)| {
                if meets(index, *offset) {
                    sample(*offset, plate(1, 0, 0.5, 0.6))
                } else {
                    sample(*offset, Vec::new())
                }
            })
            .collect();
        let covered = samples.iter().filter(|s| !s.hits.is_empty()).count();
        let walked = walk_disc(
            &DiscCorridor {
                anchor: Vec3::ZERO,
                origin: Vec3::ZERO,
                axis: AXIS,
                length: 2.0,
                radius: 0.044,
                frame,
                samples,
            },
            &volumes,
            &laws,
        )
        .unwrap();
        let event = &walked.events[0];
        (covered as f32 / k as f32, event.coverage, event.cost)
    };

    let (expected, coverage, cost) = engage(&|_: usize, offset: Vec3| offset.y > 0.0);
    assert!((coverage - expected).abs() < 1.0e-6);
    assert!((cost - 100.0 * expected).abs() < 0.5, "{cost}");

    let (_, coverage, cost) = engage(&|index: usize, _: Vec3| index == 0);
    assert!((coverage - 1.0 / k as f32).abs() < 1.0e-6, "{coverage}");
    assert!((cost - 100.0 / k as f32).abs() < 0.01, "{cost}");
}

/// The frame is TRANSPORTED, never rebuilt: a direction change that would cross any world-axis
/// fallback branch must carry the roll with it, or the sample pattern snaps mid-flight.
#[test]
fn the_disc_frame_transports_rather_than_re_rolling() {
    let frame = DiscFrame::from_axis_and_reference(Vec3::Z, Vec3::Y).unwrap();
    let mut axis = Vec3::Z;
    let mut carried = frame;
    // Walk the axis all the way onto +Y, straight through where a "cross with world Y" rule is
    // singular.
    for step in 1..=90 {
        let angle = (step as f32).to_radians();
        let next = Vec3::new(0.0, angle.sin(), angle.cos()).normalize();
        carried = carried.transport(axis, next);
        axis = next;
    }
    assert!((carried.u.length() - 1.0).abs() < 1.0e-4);
    assert!(carried.u.dot(axis).abs() < 1.0e-4);
    assert!(carried.u.cross(carried.v).dot(axis) > 0.99);
}

/// Two samples meeting DIFFERENT stacks: the shared outer plate makes them one event, and each
/// body exit carries its own members — entrance η, internal-step η and exit η are different
/// subsets and must not be collapsed into one scalar.
#[test]
fn different_stacks_on_different_samples_carry_per_boundary_coverage() {
    let volumes = table(&[(1, 1000.0), (2, 200.0)]);
    let laws = WalkLaws::default();
    let frame = DiscFrame {
        u: Vec3::X,
        v: Vec3::Y,
    };
    // Both samples cross the same outer plate; only one continues into the ammunition behind it.
    let mut deep = plate(1, 0, 0.5, 0.6);
    deep.extend(plate(2, 0, 0.6, 0.7));
    let walked = walk_disc(
        &DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 2.0,
            radius: 0.02,
            frame,
            samples: vec![
                sample(Vec3::ZERO, plate(1, 0, 0.5, 0.6)),
                sample(Vec3::X * 0.02, deep),
            ],
        },
        &volumes,
        &laws,
    )
    .unwrap();
    assert_eq!(walked.events.len(), 1);
    let event = &walked.events[0];
    assert_eq!(event.coverage, 1.0);
    // The plate's internal exit into the ammunition, which the deep sample alone saw, is its own
    // body exit beside the plate's genuine one.
    let steps: Vec<(usize, &[Entity])> = (event.exits.iter())
        .filter(|exit| exit.beyond.face().is_none())
        .map(|exit| (exit.sample, exit.exited.as_slice()))
        .collect();
    assert_eq!(steps, [(1, [volume(1)].as_slice())]);
    let coverage = |vol: u32| {
        event
            .shares
            .iter()
            .find(|share| share.entity == volume(vol))
            .expect("both volumes must appear")
            .coverage
    };
    assert_eq!(coverage(1), 1.0);
    assert_eq!(coverage(2), 0.5);
}

/// `n̄` cannot degenerate. Maximally opposed entry patches — a shell straddling a knife edge — still
/// leave an aggregate normal that leans against the axis, because the tangent gate admits a face as
/// an ENTRY only when it does. This is §13.5's repair of the point model stated as an invariant: the
/// patch average is smooth everywhere, and corners average to their bisector.
#[test]
fn the_aggregate_entry_normal_cannot_degenerate() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let frame = DiscFrame {
        u: Vec3::X,
        v: Vec3::Y,
    };
    let a = slab(1, 0, 0.5, 0.55, Vec3::new(0.0, -1.0, -0.001));
    let b = slab(1, 0, 0.5, 0.55, Vec3::new(0.0, 1.0, -0.001));
    let walked = walk_disc(
        &DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 2.0,
            radius: 0.02,
            frame,
            samples: vec![sample(Vec3::ZERO, a), sample(Vec3::X * 0.02, b)],
        },
        &volumes,
        &laws,
    )
    .expect("opposed patches still average to a usable bisector");
    let normal = walked.events[0].entry_normal;
    assert!((normal.length() - 1.0).abs() < 1.0e-5);
    assert!(AXIS.dot(normal) < 0.0, "n̄ always leans against the ray");
}

// ---------------------------------------------------------------------------------------------
// §13.3 / §13.5 / §3 — the staged resolution
// ---------------------------------------------------------------------------------------------

/// The game's damage model: fixture contact inputs; zero slope penalty isolates walk geometry.
const AP_88: Shot = Shot {
    caliber: 0.088,
    speed: 773.0,
    contact: crate::rounds::ContactPreset {
        density: 8000.0,
        slope_tan: 0.0,
    },
};

/// The capability (reference-mm) the staged-resolution fixtures fire with: fixture data.
const AP_88_CAPABILITY: f32 = 250.0;

/// A solid shot bound against the shipped registry, at the speed where its readout is `capability`
/// reference-mm. Fixture data: an 88-class body.
fn solid(capability: f32) -> (SolidShot, SolidShotState) {
    let body = super::super::RoundBody {
        mass: 10.2,
        caliber: 0.088,
        nose_factor: 0.5,
    };
    let round = SolidShot::bind(body, SubstanceRegistry::shipped_static());
    (round, round.at(super::super::speed_for(body, capability)))
}

/// [`finish`] for a solid shot whose readout is `capability` reference-mm.
fn finish_at(
    transit: &DiscWalk,
    request: &TransitRequest,
    capability: f32,
) -> Result<ResolutionPlan<SolidShotState>, WalkError> {
    let (round, state) = solid(capability);
    finish(
        transit,
        request,
        &round,
        state,
        &Limits { rest: 0.0 },
        round.body().mass,
    )
}

/// The game's damage model must retain exactly zero at κ = r = 1. The HP edge rejects
/// negative energy; subtracting fixture contributions 1.0 and 0.2 J from their rounded sum
/// breaks that invariant even though both contributions are wholly carried away.
#[test]
fn a_wholly_emitted_exchange_retains_zero_without_subtractive_roundoff() {
    let address = volume(1);
    let stretches: Vec<Stretch<()>> = [1.0, 0.2]
        .into_iter()
        .map(|energy| Stretch {
            start: 0.0,
            end: 1.0,
            before: (),
            after: (),
            resisted: vec![(0, REFERENCE_FACTOR)],
            disc: 1,
            lines: vec![(address, 0, energy)],
        })
        .collect();
    let doses = BTreeMap::from([(
        address,
        LineSum {
            chord: 2.0,
            cost: 2.0,
            ..Default::default()
        },
    )]);
    let retained = retained_lines(
        doses,
        &stretches,
        &BTreeMap::from([((0, 0), (1.0, 0)), ((1, 0), (1.0, 0))]),
    );
    assert_eq!(retained[&address].retained, 0.0);
    super::super::energy_units(retained[&address].retained as f32);

    // The game's damage model uses the same partition on a real fixture crossing's disc samples.
    let laws = WalkLaws::default();
    let slabs = [Slab::at(1, 0, 0.5, -AXIS, 0.05)];
    let volumes = table(&[(1, REFERENCE_FACTOR)]);
    let walked = walk_disc(&entrance_disc(&slabs, 3.0), &volumes, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let transit = walk_disc(&transit_disc(&request, &slabs, 3.0), &volumes, &laws).unwrap();
    let (round, state) = solid(AP_88_CAPABILITY);
    let event = &transit.events[0];
    let advanced = advance_through(&round, state, &event.encounters, &Limits { rest: 0.0 });
    let (_, mut carried) = spall_sources(
        transit.axis,
        &event.exits,
        &advanced.stretches,
        advanced.stop,
    );
    assert!(!carried.is_empty(), "the fixture reaches a body exit");
    // Fixture κ = r = 1, the accepted upper endpoint, on the crossing's reached samples.
    carried.values_mut().for_each(|(share, _)| *share = 1.0);
    let retained = retained_lines(advanced.doses, &advanced.stretches, &carried);
    for line in retained.values() {
        assert_eq!(line.retained, 0.0);
        assert!(line.debris.values().sum::<f64>() > 0.0 && line.speed_loss > 0.0);
        super::super::energy_units(line.retained as f32);
    }
}

fn transit_request(walked: &DiscWalk, shot: &Shot, laws: &WalkLaws) -> TransitRequest {
    match begin(walked, shot, laws).unwrap() {
        Begin::Transit(request) => request,
        other => panic!("expected the round to bite in, got {other:?}"),
    }
}

/// The game's damage model reads material resistance, so a soft face admits a graze that steel
/// turns. Mutant: geometric thickness alone makes every substance skid as strongly as steel.
#[test]
fn a_soft_face_bites_where_reference_steel_skids() {
    let laws = WalkLaws::default();
    // ~76° incidence, past the critical angle the steel plate below gives the fixture 88.
    let normal = Vec3::new(0.0, 0.97, -0.242).normalize();
    let soft = entrance_disc(&[Slab::at(1, 0, 0.5, normal, 0.4)], 2.0);

    let walked = walk_disc(&soft, &table(&[(1, 10.0)]), &laws).unwrap();
    transit_request(&walked, &AP_88, &laws);

    // Real armour at the same obliquity DOES deflect it — the law still works where it should.
    let plate = entrance_disc(&[Slab::at(1, 0, 0.5, normal, 0.4)], 2.0);
    let walked = walk_disc(&plate, &table(&[(1, 1000.0)]), &laws).unwrap();
    assert!(matches!(
        begin(&walked, &AP_88, &laws).unwrap(),
        Begin::Ricochet { .. }
    ));
}

/// The game's damage model reads covered thickness before coverage scales the bounce. Mutant:
/// diluting thickness by η admits the partially covered face while refusing the full face.
#[test]
fn partial_coverage_does_not_dilute_the_contact_thickness() {
    let laws = WalkLaws::default();
    let normal = Vec3::new(
        0.0,
        70.0_f32.to_radians().sin(),
        -70.0_f32.to_radians().cos(),
    );
    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    let slabs = [Slab::at(1, 0, 0.5, normal, 0.2)];
    for stride in [1, 4] {
        let corridor = disc_along(Vec3::ZERO, AXIS, frame, 0.044, 2.0, &slabs, |i| {
            i % stride == 0
        });
        let walked = walk_disc(&corridor, &table(&[(1, 1000.0)]), &laws).unwrap();
        let Begin::Ricochet { entrance, .. } = begin(&walked, &AP_88, &laws).unwrap() else {
            panic!("the fixture face skids at either coverage");
        };
        assert!((entrance.steel_equivalent - 0.2 * AXIS.dot(normal).abs()).abs() < 1.0e-5);
    }
}

/// §13.5: η scales the DEFLECTION ANGLE as well as the speed lost. A graze is a partial ricochet in
/// direction too, so 1 mm of aim can never flip the outcome between "flies past" and "full bounce".
/// At η = 1 the round keeps the striking direction's part along the surface, `√(1 − (axis · n̄)²)`;
/// below it, the speed retained blends from 1 toward that by η, as the turn does toward the
/// slide. A retained share read from a constant, or not blended by η, fails here.
#[test]
fn partial_coverage_scales_the_deflection_angle_and_the_speed_lost() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0)]);
    let normal = Vec3::new(0.0, 0.97, -0.242).normalize();
    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    let steel = [Slab::at(1, 0, 0.5, normal, 0.4)];

    let full = disc_along(Vec3::ZERO, AXIS, frame, 0.044, 2.0, &steel, |_| true);
    let full = walk_disc(&full, &volumes, &laws).unwrap();
    let (full_direction, full_scale) = match begin(&full, &AP_88, &laws).unwrap() {
        Begin::Ricochet {
            direction,
            speed_scale,
            ..
        } => (direction, speed_scale),
        other => panic!("expected a ricochet, got {other:?}"),
    };
    // At η = 1 the round leaves along the face, its part along the normal gone: restitution 0.
    let surface = full.events[0].entry_normal;
    assert!(full_direction.dot(surface).abs() < 1.0e-6);
    assert!(
        full_direction.distance((AXIS - surface * AXIS.dot(surface)).normalize()) < 1.0e-6,
        "{full_direction}"
    );
    let along_normal = AXIS.dot(surface);
    let sliding = (1.0 - along_normal * along_normal).sqrt();
    assert!(
        (full_scale - sliding).abs() < 1.0e-6,
        "{full_scale} against {sliding}"
    );
    let full_turn = AXIS.angle_between(full_direction);

    // Partial coverage turns the round proportionally less, and loses proportionally less speed.
    let mut previous_turn = full_turn;
    for stride in [2usize, 4, 6] {
        let partial = disc_along(Vec3::ZERO, AXIS, frame, 0.044, 2.0, &steel, |index| {
            index % stride == 0
        });
        let partial = walk_disc(&partial, &volumes, &laws).unwrap();
        let coverage = partial.events[0].coverage;
        match begin(&partial, &AP_88, &laws).unwrap() {
            Begin::Ricochet {
                direction,
                speed_scale,
                ..
            } => {
                let turn = AXIS.angle_between(direction);
                assert!(
                    (turn - coverage * full_turn).abs() < 1.0e-3,
                    "η = {coverage}: turned {turn}, expected {}",
                    coverage * full_turn
                );
                assert!(turn < previous_turn, "less coverage must turn it less");
                let expected = 1.0 - coverage * (1.0 - sliding);
                assert!((speed_scale - expected).abs() < 1.0e-5, "{speed_scale}");
                previous_turn = turn;
            }
            other => panic!("expected a partial ricochet at η = {coverage}: {other:?}"),
        }
    }
}

/// The game's damage model: a face holds a round that cannot bite only within the friction angle,
/// and only at full coverage, at every speed. A spent round's way to an end relies on it: gravity
/// supplies its direction, so the tilt of the face it lies on is its incidence. Mutants: a hold read
/// from speed, or one a clip can reach (a graze would stop dead).
#[test]
fn a_face_holds_a_skidding_round_within_the_friction_angle_at_full_coverage() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0)]);
    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    let limit = laws.contact_friction.atan();
    let side = frame.u;
    for speed in [0.15, 30.0] {
        let shot = Shot { speed, ..AP_88 };
        for (angle, held) in [(limit - 0.01, true), (limit + 0.01, false)] {
            let normal = (-AXIS * angle.cos() + side * angle.sin()).normalize();
            let steel = [Slab::at(1, 0, 0.5, normal, 0.4)];
            let full = disc_along(Vec3::ZERO, AXIS, frame, 0.044, 2.0, &steel, |_| true);
            let full = walk_disc(&full, &volumes, &laws).unwrap();
            match begin(&full, &shot, &laws).unwrap() {
                Begin::Held { .. } => assert!(held, "held at {speed} m/s, {angle} rad"),
                Begin::Ricochet { .. } => assert!(!held, "slid at {speed} m/s, {angle} rad"),
                other => panic!("the fixture skids at {speed} m/s: {other:?}"),
            }
            let clip = disc_along(Vec3::ZERO, AXIS, frame, 0.044, 2.0, &steel, |i| i % 2 == 0);
            let clip = walk_disc(&clip, &volumes, &laws).unwrap();
            assert!(
                matches!(begin(&clip, &shot, &laws).unwrap(), Begin::Ricochet { .. }),
                "a clip carries on at {speed} m/s, {angle} rad"
            );
        }
    }
}

/// The game's damage model: a slow round that clips an edge head-on is decided on every heading. Its
/// `sin θ` comes from a rounded dot, so a few headings read a skid with no part left along the face
/// (DERIVED: about ten of these 400). The server's march relies on it. FIXTURE DATA: at 1 m/s any part
/// along the face is a skid. Mutant: a skid that demands a direction along the face.
#[test]
fn a_slow_clip_met_head_on_is_decided_on_every_heading() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0)]);
    let shot = Shot {
        speed: 1.0,
        ..AP_88
    };
    for turn in (0..400).map(|i| i as f32) {
        let axis = Vec3::new(turn.sin(), (1.7 * turn).cos(), (2.3 * turn + 1.0).sin()).normalize();
        let steel = [Slab {
            vol: 1,
            primitive: 0,
            front: axis * 0.5,
            normal: -axis,
            thickness: 0.4,
        }];
        let frame = DiscFrame::anchored(axis).unwrap();
        let clip = disc_along(Vec3::ZERO, axis, frame, 0.044, 2.0, &steel, |i| i % 2 == 0);
        let clip = walk_disc(&clip, &volumes, &laws).unwrap();
        assert!(
            matches!(
                begin(&clip, &shot, &laws).unwrap(),
                Begin::Transit(_) | Begin::Ricochet { .. }
            ),
            "along {axis}"
        );
    }
}

/// The transit ray is anchored on the DISC AXIS, never on the covered-sample centroid — a centroid
/// would drag the shell's line of flight sideways toward whatever part of the disc touched geometry,
/// which is the lateral asymmetry §13.5 rules out.
#[test]
fn the_transit_ray_is_anchored_on_the_axis_not_the_coverage_centroid() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0)]);
    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    // Head-on plate seen by a lop-sided quarter of the disc: the covered samples all sit on one side.
    let plate = [Slab::at(1, 0, 0.5, -AXIS, 0.02)];
    let offsets = disc_offsets(&frame, 0.044, DEFAULT_RING);
    let corridor = disc_along(Vec3::ZERO, AXIS, frame, 0.044, 2.0, &plate, |index| {
        offsets[index].y > 0.01
    });
    let walked = walk_disc(&corridor, &volumes, &laws).unwrap();
    let event = &walked.events[0];
    assert!(event.coverage < 0.5);
    // The REPORTED surface is a mean and is lop-sided, exactly as §13.5 says an aggregate should be…
    assert!(event.entry_position.y > 0.01, "{}", event.entry_position);

    // …but the shell's own axis is not moved by it.
    let transit = transit_request(&walked, &AP_88, &laws).cut(corridor, 1.0);
    assert_eq!(
        transit.samples[0].offset,
        Vec3::ZERO,
        "sample 0 IS the axis"
    );
    assert!(
        transit.origin.xy().length() < 1.0e-6,
        "the transit ray drifted laterally to {}",
        transit.origin
    );
    assert!((transit.origin.z - 0.5).abs() < 1.0e-5);
}

/// Every sample hands off on the face it crossed, at its own crossing point. The transit relies on
/// each sample starting ON its face, so the entry is the corridor's and the exit pairs with it; a
/// shared plane puts some samples inside material and others short of it.
///
/// Two flush plates staggered by 1 mm — the sub-caliber authoring slop §13.7 tolerates — are one
/// crossing whose mean surface sits between them, half a millimetre inside the nearer plate. Every
/// sample resumes on its own plate's face, none is seeded, and the transit charges both plates.
///
/// FIXTURE DATA: the stagger, depths and thicknesses.
#[test]
fn every_sample_hands_off_on_the_face_it_crossed() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    let offsets = disc_offsets(&frame, 0.044, DEFAULT_RING);
    let near = Slab::at(1, 0, 0.499, -AXIS, 0.1);
    let far = Slab::at(2, 0, 0.5, -AXIS, 0.1);
    let slab_of = |sample: usize| if offsets[sample].y > 0.0 { near } else { far };
    let entrance = |length: f32| DiscCorridor {
        anchor: Vec3::ZERO,
        origin: Vec3::ZERO,
        axis: AXIS,
        length,
        radius: 0.044,
        frame,
        samples: offsets
            .iter()
            .enumerate()
            .map(|(index, offset)| {
                sample(*offset, slab_of(index).hits(*offset, AXIS, length, false))
            })
            .collect(),
    };
    let walked = walk_disc(&entrance(3.0), &volumes, &laws).unwrap();
    assert_eq!(walked.events.len(), 1, "1 mm of stagger is one crossing");
    let request = transit_request(&walked, &AP_88, &laws);

    for (sample, cut) in request.cuts.iter().enumerate() {
        assert_eq!(
            cut.at, walked.walks[sample].runs[0].start,
            "sample {sample} hands off on its own face"
        );
        assert!(cut.inside.is_empty(), "sample {sample} is seeded");
    }

    // Each sample from its own hand-off, along the incoming ray: the transit pairs and both plates
    // are charged.
    let transit = request.cut(entrance(request.reach(3.0)), 3.0);
    let transit = walk_disc(&transit, &volumes, &laws).unwrap();
    let plan = finish_at(&transit, &request, AP_88_CAPABILITY).unwrap();
    for plate in [1, 2] {
        assert!(
            plan.deposits
                .iter()
                .map(|line| &line.dose)
                .any(|dose| dose.address == volume(plate) && dose.amount > 0.0),
            "plate {plate} is charged: {:?}",
            plan.deposits
        );
    }
}

/// The game's damage model: a transit opens at exactly zero, on the run its entrance handed off on.
/// The driver collects the entrance's rays a second time and relies on the refusal: a collection
/// that lost that run on every sample, or moved it one f32 step, would resolve another contact
/// under this read.
#[test]
fn finish_refuses_a_transit_that_does_not_open_at_its_cut() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0)]);
    let slab = Slab::at(1, 0, 0.5, -AXIS, 0.05);
    let walked = walk_disc(&entrance_disc(&[slab], 3.0), &volumes, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let resolved = |slabs: &[Slab]| {
        let transit = walk_disc(&transit_disc(&request, slabs, 3.0), &volumes, &laws).unwrap();
        finish_at(&transit, &request, AP_88_CAPABILITY)
    };
    assert!(resolved(&[slab]).is_ok());

    let moved = Slab {
        front: AXIS * 0.5_f32.next_up(),
        ..slab
    };
    for collected in [vec![], vec![moved]] {
        assert!(matches!(
            resolved(&collected),
            Err(WalkError::CorridorMismatch)
        ));
    }
}

/// The game's damage model: a stretch one f64 step long is read and charged wherever it starts. It
/// is dosed at a transit's start, and past it at a charge of one; the driver panics on a contact it
/// enters without a dose. Not covered: past the start, a charge under a half can round the
/// stretch's charged length to zero, which leaves no dose.
///
/// Mutant: place a stretch by its midpoint. Rounded, that is the stretch's own end when its start's
/// significand is odd, so half of all such stretches are lost.
///
/// FIXTURE DATA: a plate one step thick, met at a start of either parity; and a softer layer one
/// step thick behind a metre of a soft one, whose transit starts at an odd significand.
#[test]
fn a_stretch_one_step_long_is_charged() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 10.0), (2, 5.0)]);
    let behind = 1.25_f64.next_up();
    for hits in [
        plate(1, 0, 0.5, 0.5_f64.next_up()),
        plate(1, 0, 0.5_f64.next_up(), 0.5_f64.next_up().next_up()),
        [
            plate(1, 0, 0.25, behind),
            plate(2, 1, behind, behind.next_up()),
        ]
        .concat(),
    ] {
        let rays = |length: f32| point_disc(length, sample(Vec3::ZERO, hits.clone()));
        let walked = walk_disc(&rays(2.0), &volumes, &laws).unwrap();
        let request = transit_request(&walked, &AP_88, &laws);
        assert!(request.entrance.steel_equivalent > 0.0, "{hits:?}");
        assert!(request.entrance.resistance_charge > 0.0, "{hits:?}");

        let transit = request.cut(rays(request.reach(2.0)), 2.0);
        let transit = walk_disc(&transit, &volumes, &laws).unwrap();
        let plan = finish_at(&transit, &request, AP_88_CAPABILITY).unwrap();
        assert!(matches!(plan.outcome, Outcome::Perforated { .. }));
        // Two faces a layer: one dose and one body exit for each.
        assert_eq!(plan.deposits.len(), hits.len() / 2, "{hits:?}");
        assert_eq!(plan.spall.len(), hits.len() / 2, "{hits:?}");
        assert!(
            plan.fuze.iter().all(|exit| exit.plate_met > 0.0),
            "{hits:?}"
        );
    }
}

/// Capability exhausted partway through a factor CHANGE: the round comes to rest where its state
/// does, not at `span × cap/cost`, and per-entity damage is CLIPPED at that progress — a round that
/// dies in the plate deposits nothing in the crewman behind it.
#[test]
fn capability_exhausted_midway_stops_the_round_and_clips_damage() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0), (2, 10.0)]);
    // 100 mm of RHA head-on, then a crewman.
    let slabs = [
        Slab::at(1, 0, 0.5, -AXIS, 0.1),
        Slab::at(2, 0, 0.6, -AXIS, 0.3),
    ];
    let walked = walk_disc(&entrance_disc(&slabs, 3.0), &volumes, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let transit = walk_disc(&transit_disc(&request, &slabs, 3.0), &volumes, &laws).unwrap();
    let plan = finish_at(&transit, &request, 60.0).unwrap();

    // Head-on, so the handoff is the plate's own face: 60 reference-mm dies 60 mm in.
    match plan.outcome {
        Outcome::Embedded { t, .. } => assert!((t - 0.06).abs() < 1.0e-3, "{t}"),
        other => panic!("expected an embed, got {other:?}"),
    }
    assert!((plan.cost_spent - 60.0).abs() < 0.1);
    let armour = plan
        .deposits
        .iter()
        .map(|line| &line.dose)
        .find(|d| d.address == volume(1))
        .expect("the plate it died in must be charged");
    assert!(
        (armour.line_chord().unwrap() - 0.06).abs() < 1.0e-3,
        "{armour:?}"
    );
    assert!(
        !plan
            .deposits
            .iter()
            .map(|line| &line.dose)
            .any(|d| d.address == volume(2)),
        "a round that stopped in the plate cannot wound the crewman behind it"
    );
    assert!(
        plan.spall.is_empty(),
        "the body the round stops inside throws nothing"
    );
}

/// An exit the round reaches throws even when the round stops in a later body of the same
/// crossing; the body it stops inside throws nothing. The plate met there is material-weighted real
/// chord, independent of potency work. Fixture: 20 mm of steel in contact with two metres of a
/// 150-factor block, which the round cannot cross.
#[test]
fn exits_before_a_stop_throw_and_the_stopped_body_throws_nothing() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0), (2, 150.0)]);
    let slabs = [
        Slab::at(1, 0, 0.5, -AXIS, 0.02),
        Slab::at(2, 0, 0.52, -AXIS, 2.0),
    ];
    let walked = walk_disc(&entrance_disc(&slabs, 4.0), &volumes, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let transit = walk_disc(&transit_disc(&request, &slabs, 4.0), &volumes, &laws).unwrap();
    let plan = finish_at(&transit, &request, AP_88_CAPABILITY).unwrap();

    assert!(matches!(plan.outcome, Outcome::Embedded { .. }));
    let [step] = walls(&plan)[..] else {
        panic!("one wall left: {:?}", plan.spall);
    };
    assert!(
        step.iter().all(|source| source.beyond.face().is_none()),
        "an internal step has no face"
    );
    // DERIVED: 20 mm head-on at 1000 per metre.
    let exit = left(&plan, step);
    assert!((exit.plate_met - 20.0).abs() < 0.05, "{exit:?}");
    let (round, state) = solid(AP_88_CAPABILITY);
    assert!(exit.speed < state.speed as f32 && exit.speed > 0.0);
    let slowed = super::super::speed_for(round.body(), AP_88_CAPABILITY - exit.plate_met);
    assert!((exit.speed / slowed - 1.0).abs() < 1.0e-3, "{exit:?}");
}

/// The game's damage model: each reached body's exit speed decreases as its positive resistance
/// spends energy; the last exit is the residual. Fuze continuation relies on these exit states.
#[test]
fn each_exit_has_its_speed_and_the_last_is_the_residual() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0), (2, 10.0)]);
    let slabs = [
        Slab::at(1, 0, 0.5, -AXIS, 0.1),
        Slab::at(2, 0, 0.6, -AXIS, 0.3),
    ];
    let walked = walk_disc(&entrance_disc(&slabs, 3.0), &volumes, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let transit = walk_disc(&transit_disc(&request, &slabs, 3.0), &volumes, &laws).unwrap();
    let plan = finish_at(&transit, &request, AP_88_CAPABILITY).unwrap();

    assert!(matches!(plan.outcome, Outcome::Perforated { .. }));
    let [plate, crew] = walls(&plan)[..] else {
        panic!("two walls left: {:?}", plan.spall);
    };
    let (_, state) = solid(AP_88_CAPABILITY);
    let (behind, out) = (left(&plan, plate), left(&plan, crew));
    assert!(behind.speed > out.speed && behind.speed < state.speed as f32);
    assert_eq!(out.speed, plan.state.speed as f32);
    assert!(plate.iter().all(|source| source.beyond.face().is_none()));
    for source in crew {
        let face = source.beyond.face().expect("it leaves into air");
        assert!(
            face.dot(source.direction) > 0.0,
            "a genuine exit's face normal points out of the body, along the round"
        );
    }
}

/// A volume table from `(volume, substance, factor)` triples, each of the fixture debris ratio.
fn substance_table(entries: &[(u32, SubstanceId, f32)]) -> VolumeTable {
    debris_table(
        &entries
            .iter()
            .map(|&(v, substance, factor)| (v, substance, factor, FIXTURE_DEBRIS_RATIO))
            .collect::<Vec<_>>(),
    )
}

/// A volume table from `(volume, substance, factor, debris ratio)` rows.
fn debris_table(entries: &[(u32, SubstanceId, f32, f32)]) -> VolumeTable {
    VolumeTable::new(entries.iter().map(|&(v, substance, factor, debris_ratio)| {
        (
            volume(v),
            VolumeMaterial {
                substance,
                feedback: crate::substances::SurfaceFeedback::fixture(),
                factor,
                debris_ratio,
            },
        )
    }))
}

/// Metres between the lines' exits from one head-on face: f32 rounding of their positions.
const FACE: f64 = 1.0e-6;

/// The round as the last of its lines leaves the wall that throws `wall`, met head-on.
fn left(plan: &ResolutionPlan<SolidShotState>, wall: &[SpallSource]) -> FuzeExit {
    *(plan.fuze.iter())
        .rfind(|exit| exit.t <= wall[0].t + FACE)
        .expect("a source is thrown from a line's exit")
}

/// What the lines throw at each face they leave together, met head-on.
fn walls(plan: &ResolutionPlan<SolidShotState>) -> Vec<&[SpallSource]> {
    (plan.spall.chunk_by(|a, b| b.t - a.t < FACE)).collect()
}

/// J thrown at one wall, all its lines together.
fn thrown(wall: &[SpallSource]) -> f64 {
    wall.iter().map(|source| f64::from(source.emitted)).sum()
}

/// A head-on 88 at [`AP_88_CAPABILITY`] through `slabs`.
fn plan_through(volumes: &VolumeTable, slabs: &[Slab]) -> ResolutionPlan<SolidShotState> {
    let laws = WalkLaws::default();
    let walked = walk_disc(&entrance_disc(slabs, 3.0), volumes, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let transit = walk_disc(&transit_disc(&request, slabs, 3.0), volumes, &laws).unwrap();
    finish_at(&transit, &request, AP_88_CAPABILITY).unwrap()
}

/// [`plan_through`] with each line of the round meeting `hits` of its own index.
fn plan_by_line(
    volumes: &VolumeTable,
    hits: impl Fn(usize) -> Vec<FaceHit>,
) -> ResolutionPlan<SolidShotState> {
    let laws = WalkLaws::default();
    let rays = |length: f32| {
        let mut disc = entrance_disc(&[], length);
        for (line, sample) in disc.samples.iter_mut().enumerate() {
            sample.hits = hits(line);
        }
        disc
    };
    let walked = walk_disc(&rays(3.0), volumes, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let transit = request.cut(rays(request.reach(3.0)), 3.0);
    let transit = walk_disc(&transit, volumes, &laws).unwrap();
    finish_at(&transit, &request, AP_88_CAPABILITY).unwrap()
}

/// The fuze feels every line of the round, each by the thickest single body it has left: two plates
/// side by side across the face count as one plate would, and two walls one behind the other on a
/// line never add up. A mean over the lines of one plate alone reads the side-by-side pair at half;
/// a sum along a line reads the two walls at double. Which thin parts arm a burst round rests on
/// it. Fixture: 50 mm plates of two substances; then two 30 mm walls 133 mm apart on every line but
/// one, which crosses soft matter over both and so holds them in one crossing.
#[test]
fn the_fuze_reads_the_thickest_body_each_line_has_left() {
    let steel = SubstanceId::fixture(1000.0);
    let volumes = substance_table(&[
        (1, steel, 1000.0),
        (2, SubstanceId::probe(), 1000.0),
        (3, SubstanceId::fixture(10.0), 10.0),
    ]);
    let last = |plan: ResolutionPlan<SolidShotState>| plan.fuze.last().unwrap().plate_met;
    let whole = last(plan_by_line(&volumes, |_| plate(1, 0, 0.5, 0.55)));
    let halves = last(plan_by_line(&volumes, |line| {
        plate(if line < 7 { 1 } else { 2 }, 0, 0.5, 0.55)
    }));
    assert_eq!(halves, whole);

    let walls = plan_by_line(&volumes, |line| match line {
        12 => plate(3, 0, 0.5, 0.7),
        _ => [plate(1, 0, 0.5, 0.53), plate(1, 1, 0.663, 0.693)].concat(),
    });
    // DERIVED: 30 mm at 1000 per metre on twelve lines, 200 mm at 10 per metre on the other.
    let expected = (12.0 * 30.0 + 2.0) / 13.0;
    let met = last(walls);
    assert!((met - expected).abs() < 0.01, "{met}, not {expected}");
}

/// Every line throws its own share of what the round lost, from where that line left the wall. Doses
/// behind a wall rely on it: a share laid with another line's starts at a wall it never met, or in
/// the bore between two. Fixture: a tube crossed from the side, its walls 10 mm thick and 180 mm
/// apart. Lines 0 to 3 miss the near wall and 4 to 7 the far one, 8 to 11 cross both, and 12 runs
/// along its side in steel all the way, which holds the rest in one crossing.
#[test]
fn each_line_throws_its_own_share_from_the_wall_it_left() {
    const NEAR: f32 = 0.51;
    const FAR: f32 = 0.7;
    let volumes = table(&[(1, 1000.0)]);
    let near = || shell_plate(1, 0, 0, 0.5, f64::from(NEAR));
    let far = || shell_plate(1, 0, 1, 0.69, f64::from(FAR));
    let plan = plan_by_line(&volumes, |line| match line {
        0..4 => far(),
        4..8 => near(),
        8..12 => [near(), far()].concat(),
        _ => plate(1, 0, 0.5, f64::from(FAR)),
    });
    let mut left: Vec<Vec<f32>> = vec![Vec::new(); 13];
    for (exit, source) in plan.crossing.exits.iter().zip(&plan.spall) {
        left[exit.sample].push(source.position.dot(AXIS));
    }
    for (line, depths) in left.iter().enumerate() {
        let expected: &[f32] = match line {
            4..8 => &[NEAR],
            8..12 => &[NEAR, FAR],
            _ => &[FAR],
        };
        assert_eq!(depths.len(), expected.len(), "line {line}: {depths:?}");
        for (depth, wall) in depths.iter().zip(expected) {
            assert!((depth - wall).abs() < 1.0e-5, "line {line}: {depths:?}");
        }
    }
    // DERIVED: every line first meets 10 mm of the same steel, so each has a thirteenth of what the
    // round lost over them; and every line is out at the end, so together they throw the share of
    // all it lost.
    let (round, state) = solid(AP_88_CAPABILITY);
    let lost = |speed: f64| {
        let share = f64::from(plan.spall[0].field_share());
        share * 0.5 * f64::from(round.body().mass) * (state.speed.powi(2) - speed.powi(2))
    };
    let first = lost(f64::from(plan.fuze[0].speed)) / 13.0;
    for source in &plan.spall[..12] {
        let part = f64::from(source.emitted) / first;
        assert!((part - 1.0).abs() < 1.0e-4, "{part} of a line's share");
    }
    let all: f64 = (plan.spall.iter())
        .map(|source| f64::from(source.emitted))
        .sum();
    assert!(
        (all / lost(plan.state.speed) - 1.0).abs() < 1.0e-4,
        "{all} J"
    );
}

/// Every line's exits lie on the crossing's one clock, whatever each hands off on: a later one is
/// later for the round, never at a higher speed and never past where the flight is handed back. The
/// fuze's count relies on it. An exit placed by where it lies along the axis spreads the lines of an
/// oblique plate and passes the crossing's end. Fixture: a 50 mm plate at 45 degrees, which the lines
/// leave together; then a line past the plate's edge, first met by a 100 mm part further back, whose
/// progress counts from its own face.
#[test]
fn a_later_exit_is_later_for_the_round() {
    const ROUNDING: f64 = 1.0e-6;
    let volumes = table(&[(1, 1000.0), (2, 500.0)]);
    let tilted = plan_through(
        &volumes,
        &[Slab::at(1, 0, 0.5, Vec3::new(0.0, 1.0, -1.0), 0.05)],
    );
    let edge = plan_by_line(&volumes, |line| match line {
        12 => plate(2, 0, 0.54, 0.64),
        _ => plate(1, 0, 0.5, 0.55),
    });
    for plan in [&tilted, &edge] {
        assert_eq!(plan.fuze.len(), 13);
        assert!((plan.fuze.windows(2)).all(|two| two[1].speed <= two[0].speed));
        let (last, end) = (plan.fuze[12], plan.crossing.end);
        assert_eq!((last.t, last.speed), (end, plan.state.speed as f32));
    }
    let end = tilted.crossing.end;
    assert!((tilted.fuze.iter()).all(|exit| end - exit.t < ROUNDING));
    assert!((edge.fuze[12].t - 0.1).abs() < ROUNDING, "{:?}", edge.fuze);
}

/// The game's damage model emits the debris share times the capped exit-strength ratio of
/// the core's work. Constructions and pool dose rely on softer exits reducing emission while
/// reference-and-harder exits use the same share. All factors and chords are fixture data.
#[test]
fn a_softer_exit_reduces_debris_and_reference_strength_caps_the_share() {
    let (round, state) = solid(AP_88_CAPABILITY);
    for factor in [10.0, 40.0, 500.0, REFERENCE_FACTOR, 1500.0] {
        let chord = if factor >= 500.0 { 0.05 } else { 0.25 };
        let table = substance_table(&[(1, SubstanceId::fixture(factor), factor)]);
        let plan = plan_through(&table, &[Slab::at(1, 0, 0.5, -AXIS, chord)]);
        let [wall] = walls(&plan)[..] else {
            panic!("one fixture wall: {:?}", plan.spall)
        };
        let lost =
            0.5 * f64::from(round.body().mass) * (state.speed.powi(2) - plan.state.speed.powi(2));
        let expected = lost
            * f64::from(crate::ballistics::spall_cone::cone_energy().debris_share())
            * f64::from((factor / REFERENCE_FACTOR).min(1.0));
        assert!(expected > 0.0);
        assert!((thrown(wall) / expected - 1.0).abs() < 1e-5);
    }
}

/// Plates of equal factor in contact are one plate, whatever their substances: 50 mm + 50 mm of two
/// equal-factor substances throws at the far face alone, as much as 100 mm of either throws.
#[test]
fn equal_factor_plates_in_contact_throw_once_with_the_summed_plate_met() {
    let rha = SubstanceId::fixture(1000.0);
    let probe = SubstanceId::probe();
    let pair = substance_table(&[(1, rha, 1000.0), (2, probe, 1000.0)]);
    let split = plan_through(
        &pair,
        &[
            Slab::at(1, 0, 0.5, -AXIS, 0.05),
            Slab::at(2, 1, 0.55, -AXIS, 0.05),
        ],
    );
    let [far] = walls(&split)[..] else {
        panic!("one wall: {:?}", split.spall);
    };
    assert!(
        far.iter().all(|source| source.beyond.face().is_some()),
        "the far face is a genuine exit"
    );

    for (vol, substance) in [(1, rha), (2, probe)] {
        let single = substance_table(&[(vol, substance, 1000.0)]);
        let whole = plan_through(&single, &[Slab::at(vol, 0, 0.5, -AXIS, 0.1)]);
        let [plate] = walls(&whole)[..] else {
            panic!("one wall: {:?}", whole.spall);
        };
        assert_eq!(thrown(far), thrown(plate));
        let (exit, one) = (left(&split, far), left(&whole, plate));
        assert_eq!((exit.plate_met, exit.speed), (one.plate_met, one.speed));
    }
}

/// The game's damage model: a plate throws `κ r ½ m (v_entry² − v_exit²)`, its share of the
/// kinetic energy the round lost crossing it, whatever the round's mass, calibre or speed. Fixture
/// bodies and speeds, all perforating one 50 mm fixture plate of the reference factor head-on (a
/// strength ratio of 1). A share read from the spend, the speed ratio, the hole's calibre or an HP
/// unit fails here; every dose behind a plate, the pen cam's bands and the energy a construction
/// crushes with rest on it.
#[test]
fn a_plate_throws_its_share_of_the_energy_the_round_lost() {
    let laws = WalkLaws::default();
    let table = substance_table(&[(1, SubstanceId::fixture(REFERENCE_FACTOR), REFERENCE_FACTOR)]);
    let slabs = [Slab::at(1, 0, 0.5, -AXIS, 0.05)];
    let walked = walk_disc(&entrance_disc(&slabs, 3.0), &table, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let transit = walk_disc(&transit_disc(&request, &slabs, 3.0), &table, &laws).unwrap();
    // (mass kg, calibre m, speed m/s): fixture rounds, a heavy slow one and a light fast one among
    // them; each reads more than the plate's 50 reference-mm.
    let rounds = [
        (10.2, 0.088, 800.0),
        (10.2, 0.088, 600.0),
        (6.8, 0.075, 900.0),
        (1.9, 0.036, 1100.0),
        (20.0, 0.122, 700.0),
    ];
    for (mass, caliber, speed) in rounds {
        let body = super::super::RoundBody {
            mass,
            caliber,
            nose_factor: 0.5,
        };
        let round = SolidShot::bind(body, SubstanceRegistry::shipped_static());
        let plan = finish(
            &transit,
            &request,
            &round,
            round.at(speed),
            &Limits { rest: 0.0 },
            body.mass,
        )
        .unwrap();
        assert!(
            matches!(plan.outcome, Outcome::Perforated { .. }),
            "{mass} kg"
        );
        let [wall] = walls(&plan)[..] else {
            panic!("one wall: {:?}", plan.spall);
        };
        let (v_in, v_out) = (speed as f64, plan.state.speed);
        let lost = 0.5 * mass as f64 * (v_in * v_in - v_out * v_out);
        let share = crate::ballistics::spall_cone::cone_energy().debris_share() as f64;
        let carried = thrown(wall);
        assert!(
            (carried / (share * lost) - 1.0).abs() < 1.0e-5,
            "{mass} kg at {speed} m/s: {carried} J against {lost} J lost"
        );
    }
}

/// The cone's ratio, and so its half-angle, is its rear layer's hardest substance's
/// ([`SampleExit::hardest`]): a body of a softer front and a harder rear in contact, of
/// different debris ratios, throws at the rear's ratio whichever way the ratios run, and a
/// plate of either alone throws at its own. A ratio read from the front layer, the greater of the
/// body's, or one global ratio fails here; the throw's field descriptor rests on it. Fixture
/// factors and ratios, 50 mm plates head-on.
#[test]
fn the_cone_ratio_is_the_rear_layers_substance() {
    let soft = SubstanceId::fixture(800.0);
    let hard = SubstanceId::fixture(REFERENCE_FACTOR);
    for (soft_ratio, hard_ratio) in [(1.5, 3.0), (3.0, 1.5)] {
        let rows = [
            (1, soft, 800.0, soft_ratio),
            (2, hard, REFERENCE_FACTOR, hard_ratio),
        ];
        let plan = plan_through(
            &debris_table(&rows),
            &[
                Slab::at(1, 0, 0.5, -AXIS, 0.05),
                Slab::at(2, 1, 0.55, -AXIS, 0.05),
            ],
        );
        let [wall] = walls(&plan)[..] else {
            panic!("a step up continues the body: {:?}", plan.spall);
        };
        let ratios = |wall: &[SpallSource], ratio: f32| {
            wall.iter().all(|source| source.debris_ratio == ratio)
        };
        assert!(ratios(wall, hard_ratio), "the rear layer's ratio");
        for row in rows {
            let alone = plan_through(
                &debris_table(&[row]),
                &[Slab::at(row.0, 0, 0.5, -AXIS, 0.05)],
            );
            let [plate] = walls(&alone)[..] else {
                panic!("one wall: {:?}", alone.spall);
            };
            assert!(ratios(plate, row.3), "a plate alone throws at its own");
        }
    }
}

/// Only a step into softer material or air throws; a step into harder or equal material continues
/// the body, so the next softer step throws for everything met since the last. Fixture stacks, 50 mm plates in contact, head-on.
#[test]
fn only_a_softer_step_throws() {
    let rha = SubstanceId::fixture(1000.0);
    let probe = SubstanceId::probe();
    let cast = SubstanceId::fixture(900.0);
    let flesh = SubstanceId::fixture(10.0);
    let volumes = substance_table(&[
        (1, rha, 1000.0),
        (2, probe, 1000.0),
        (3, cast, 900.0),
        (4, flesh, 10.0),
        (5, rha, 1000.0),
    ]);
    let (_, state) = solid(AP_88_CAPABILITY);
    let entry = state.speed as f32;

    // Hard, then equal, then softer: one internal throw summing both plates, then the far face.
    let hard_equal = plan_through(
        &volumes,
        &[
            Slab::at(1, 0, 0.5, -AXIS, 0.05),
            Slab::at(2, 1, 0.55, -AXIS, 0.05),
            Slab::at(4, 2, 0.6, -AXIS, 0.3),
        ],
    );
    let into_air = |wall: &[SpallSource]| {
        let air = wall[0].beyond.face().is_some();
        assert!((wall.iter()).all(|source| source.beyond.face().is_some() == air));
        air
    };
    let [steel, crew] = walls(&hard_equal)[..] else {
        panic!("two walls: {:?}", hard_equal.spall);
    };
    assert!(!into_air(steel) && into_air(crew));
    let (steel, crew) = (left(&hard_equal, steel), left(&hard_equal, crew));
    assert!(steel.speed > crew.speed && steel.speed < entry);
    // DERIVED: 100 mm at 1000 per metre, thicker than the 300 mm at 10 per metre behind it.
    assert!((steel.plate_met - 100.0).abs() < 0.1, "{steel:?}");
    assert_eq!(crew.plate_met, steel.plate_met, "the thickest body so far");

    // Soft, then hard: no throw at the step up; one at the far face for both plates.
    let soft_hard = plan_through(
        &volumes,
        &[
            Slab::at(3, 0, 0.5, -AXIS, 0.05),
            Slab::at(1, 1, 0.55, -AXIS, 0.05),
        ],
    );
    let [wall] = walls(&soft_hard)[..] else {
        panic!("one wall: {:?}", soft_hard.spall);
    };
    assert!(into_air(wall));
    // DERIVED: 50 mm at 900 per metre plus 50 mm at 1000 per metre.
    let far = left(&soft_hard, wall);
    assert!((far.plate_met - 95.0).abs() < 0.1, "{far:?}");

    // Hard, softer, hard: a throw at the step down, then one at the far face for what followed it.
    let dip = plan_through(
        &volumes,
        &[
            Slab::at(1, 0, 0.5, -AXIS, 0.05),
            Slab::at(3, 1, 0.55, -AXIS, 0.05),
            Slab::at(5, 2, 0.6, -AXIS, 0.05),
        ],
    );
    let [first, last] = walls(&dip)[..] else {
        panic!("two walls: {:?}", dip.spall);
    };
    assert!(!into_air(first) && into_air(last));
    let (first, last) = (left(&dip, first), left(&dip, last));
    assert!(first.speed > last.speed && first.speed < entry);
    // DERIVED: 50 mm at 1000 per metre; then 50 mm at 900 plus 50 mm at 1000.
    assert!((first.plate_met - 50.0).abs() < 0.1, "{first:?}");
    assert!((last.plate_met - 95.0).abs() < 0.1, "{last:?}");
}

/// Enough capability and the same stack perforates: full cost spent, the crewman charged for HIS
/// chord at HIS factor (§13.2's damage law: no stronger volume overlaps him), the line's doses and
/// the fields' carried energy together the energy the round lost, spent once (§5), the crewman's
/// dose what his own body keeps of the energy lost in him, and the exit throws spall.
#[test]
fn a_perforation_charges_every_entity_for_its_own_material() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0), (2, 10.0)]);
    let slabs = [
        Slab::at(1, 0, 0.5, -AXIS, 0.1),
        Slab::at(2, 0, 0.6, -AXIS, 0.3),
    ];
    let walked = walk_disc(&entrance_disc(&slabs, 3.0), &volumes, &laws).unwrap();
    let request = transit_request(&walked, &AP_88, &laws);
    let transit = walk_disc(&transit_disc(&request, &slabs, 3.0), &volumes, &laws).unwrap();
    let plan = finish_at(&transit, &request, AP_88_CAPABILITY).unwrap();

    assert!(matches!(plan.outcome, Outcome::Perforated { .. }));
    assert!((plan.cost_spent - 103.0).abs() < 0.5, "{}", plan.cost_spent);
    let crew = plan
        .deposits
        .iter()
        .map(|line| &line.dose)
        .find(|d| d.address == volume(2))
        .expect("the crewman transited must be charged");
    assert!((crew.line_chord().unwrap() - 0.3).abs() < 1.0e-3);
    let cost = |dose: &Dose| match dose.source {
        DoseSource::Line { cost, .. } => cost,
        DoseSource::Field { .. } => panic!("a line dose"),
    };
    assert!(
        (cost(crew) - 3.0).abs() < 0.05,
        "the crewman's cost is his own factor's"
    );
    let (round, state) = solid(AP_88_CAPABILITY);
    let lost = 0.5 * round.body().mass as f64 * (state.speed.powi(2) - plan.state.speed.powi(2));
    let dealt: f64 = plan
        .deposits
        .iter()
        .map(|line| &line.dose)
        .map(|dose| dose.amount as f64)
        .sum();
    let carried: f64 = plan.spall.iter().map(|cone| cone.emitted as f64).sum();
    assert!(carried > 0.0, "the exits' cones carry energy out");
    let exchange_retained: f64 = plan
        .deposits
        .iter()
        .map(|exchange| f64::from(exchange.dose.amount))
        .sum();
    let exchange_debris: f64 = plan
        .deposits
        .iter()
        .map(|exchange| {
            exchange
                .debris
                .iter()
                .map(|(_, energy)| f64::from(*energy))
                .sum::<f64>()
        })
        .sum();
    let momentum: Vec3 = plan.deposits.iter().map(|exchange| exchange.momentum).sum();
    let expected = f64::from(round.body().mass) * (state.speed - plan.state.speed);
    assert_eq!(exchange_retained, dealt);
    assert!((exchange_debris / carried - 1.0).abs() < 1.0e-6);
    assert!((f64::from(momentum.dot(AXIS)) / expected - 1.0).abs() < 1.0e-6);
    assert!(
        ((dealt + carried) / lost - 1.0).abs() < 1.0e-5,
        "line and fields spend the energy lost once: {dealt} J + {carried} J against {lost} J"
    );
    let [plate, his_body] = walls(&plan)[..] else {
        panic!("the plate's exits and the crewman's: {:?}", plan.spall);
    };
    // The crewman is crossed after the plate, at the plate's exit speed: his dose is what his own
    // body keeps of what the round lost behind it, never his cost's share of the whole crossing's
    // energy.
    let behind = left(&plan, plate).speed as f64;
    let his = 0.5 * round.body().mass as f64 * (behind.powi(2) - plan.state.speed.powi(2));
    let kept = his * (1.0 - his_body[0].field_share() as f64);
    assert!(
        (crew.amount as f64 / kept - 1.0).abs() < 1.0e-3,
        "the crewman's dose is what his body keeps: {} J against {kept} J",
        crew.amount
    );
}

/// An empty disc decides nothing — no fabricated entrance, no fabricated terminal (§13.6's "no
/// fabricated events").
#[test]
fn an_empty_disc_is_a_miss() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0)]);
    let walked = walk_disc(&entrance_disc(&[], 2.0), &volumes, &laws).unwrap();
    assert!(walked.events.is_empty());
    assert_eq!(begin(&walked, &AP_88, &laws), Ok(Begin::Miss));
}

// ---------------------------------------------------------------------------------------------
// Mutant-ledger fixtures
// ---------------------------------------------------------------------------------------------
//
// Each of these was written because an adversarial review MUTATED the law it names and the whole
// suite stayed green. A test that cannot fail when its law is deleted is not testing the law, and
// the gap is always the same shape: the fixture happened to sit where the mutation makes no
// difference. They are kept apart from the tests they harden only so that the reason they exist
// stays legible.

/// `max` over the covering volumes, never "whichever active entity comes last". The fixture runs in
/// BOTH id orders, because one of them ends on the steel and cannot tell the two apart, and the
/// assertion is equality, not merely "not lower": flesh clipped into a turret wall must change the
/// cost by exactly nothing.
///
/// A boundary buried under equal-or-higher factor fires nothing either (§13.4): a second shell of
/// the steel's own factor inside it, and the flesh inside both, leave the events the bare plate's.
/// Inside the union there is no field step, so no ricochet, spall, impact or normal.
#[test]
fn a_weaker_volume_inside_steel_cannot_dilute_it_in_either_id_order() {
    for (steel, flesh) in [(9u32, 1u32), (1u32, 9u32)] {
        let twin = 5u32;
        let volumes = table(&[(steel, 1000.0), (twin, 1000.0), (flesh, 10.0)]);
        let bare = walk(&corridor(2.0, plate(steel, 0, 0.2, 0.8)), &volumes);
        let mut clipped = plate(steel, 0, 0.2, 0.8);
        clipped.extend(plate(twin, 1, 0.25, 0.75));
        clipped.extend(plate(flesh, 0, 0.3, 0.5));
        let clipped = walk(&corridor(2.0, clipped), &volumes);
        assert_eq!(
            bare.cost.to_bits(),
            clipped.cost.to_bits(),
            "steel id {steel}, flesh id {flesh}: {} vs {}",
            bare.cost,
            clipped.cost
        );
        assert_eq!(bare.spans, clipped.spans);
        assert_eq!(
            bare.events, clipped.events,
            "only the exposed union boundary is an event"
        );
        // …and the flesh still presents ITS OWN chord, at its own factor: a presence readout, the
        // dose being the steel's (§13.2's damage law).
        let share = clipped
            .presence
            .iter()
            .find(|p| p.entity == volume(flesh))
            .expect("the clipped volume is still present");
        assert!((share.cost - 2.0).abs() < 1.0e-3, "{}", share.cost);
    }
}

/// The weld FACE-COMPATIBILITY guard needs a fixture every other guard passes: an unrelated plate
/// downrange is rejected by the perpendicular-gap guard first and never reaches it.
///
/// Here both faces are near-tangent and face the SAME way — a wedge tip, not two sides of a void.
/// Every other guard passes (0.9 mm perpendicular, 20 mm lookahead, inside the chain budget), so
/// only face compatibility can reject it.
#[test]
fn a_micro_gap_between_same_facing_faces_does_not_weld() {
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let grazing_out = Vec3::new(0.0, 0.999, 0.045);
    let grazing_in = Vec3::new(0.0, 0.999, -0.045);

    // Same-facing: `n_exit · n_entry ≈ +1`. Not a gap with two sides.
    let mut same = oblique_plate(
        1,
        0,
        0,
        0.2,
        0.3,
        Vec3::new(0.0, -0.999, -0.045),
        grazing_out,
    );
    same.extend(oblique_plate(
        2,
        0,
        0,
        0.32,
        0.42,
        grazing_in,
        Vec3::new(0.0, -0.999, 0.045),
    ));
    let same = walk(&corridor(2.0, same), &volumes);
    assert_eq!(same.runs.len(), 2, "same-facing micro-gaps are not one run");

    // The control: identical geometry and identical gap, faces OPPOSED. Now it welds, so the
    // rejection above is the face test and nothing else.
    let mut opposed = oblique_plate(
        1,
        0,
        0,
        0.2,
        0.3,
        Vec3::new(0.0, -0.999, -0.045),
        grazing_out,
    );
    opposed.extend(oblique_plate(
        2,
        0,
        0,
        0.32,
        0.42,
        Vec3::new(0.0, -0.999, -0.045),
        Vec3::new(0.0, 0.999, 0.045),
    ));
    let opposed = walk(&corridor(2.0, opposed), &volumes);
    assert_eq!(opposed.runs.len(), 1);
    assert_eq!(opposed.runs[0].joints, 1);
}

/// Deleting the weld LOOKAHEAD ceiling also left the suite green. At grazing incidence
/// `|axis · n| → 0` turns any along-ray distance into a small perpendicular one, so without a hard
/// bound the weld reaches arbitrarily far downrange. 60 mm along the ray is 1.2 mm perpendicular
/// here — inside the 2 mm tolerance, and rejected only by the 50 mm ceiling.
#[test]
fn a_long_grazing_gap_is_rejected_by_the_lookahead_ceiling() {
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let out = Vec3::new(0.0, 0.9998, 0.02);
    let into = Vec3::new(0.0, -0.9998, -0.02);
    let pair = |gap: f32| {
        let mut hits = oblique_plate(1, 0, 0, 0.2, 0.3, into, out);
        hits.extend(oblique_plate(2, 0, 0, (0.3 + gap) as f64, 0.5, into, out));
        walk(&corridor(2.0, hits), &volumes)
    };
    // 60 mm along the ray: 1.2 mm perpendicular, so every other guard would let it through.
    assert_eq!(pair(0.06).runs.len(), 2, "60 mm of void is not a micro-gap");
    // 40 mm, same faces, same 0.8 mm perpendicular reading: inside the ceiling, so it welds.
    assert_eq!(pair(0.04).runs.len(), 1);
}

/// A FRAGMENT is a shell with r → 0 and k = 1 (§13.5), so it must reduce EXACTLY to the single-ray
/// walk — bitwise, not approximately.
///
/// A single covered sample IS the disc mean, and re-normalizing it changes the low bits. An
/// axis-aligned normal cannot see that — exactly `-Z` normalizes to itself. Search for an oblique
/// normal where `normalize` is genuinely not idempotent, then assert the fragment degeneracy on
/// THAT.
#[test]
fn the_fragment_degeneracy_survives_a_normal_that_normalization_would_move() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0), (2, 200.0)]);
    // Search on the value that actually REACHES the walk: the fixture normalizes what it is given,
    // the walk's aggregation normalizes again, and the mutant normalizes a third time. Only the
    // last of those may move the bits, so the candidate has to be tested at that exact depth.
    let front = (1..200_000u32)
        .map(|step| Vec3::new(0.0, step as f32 * 3.7e-5, -1.0))
        .find(|raw| {
            let once = unit_or_zero(raw.normalize());
            unit_or_zero(once).to_array() != once.to_array()
        })
        .expect("some oblique f32 normal must survive normalization with different bits");

    let mut hits = oblique_plate(1, 0, 0, 0.25, 0.375, front, -front);
    // A second, softer plate past the weld lookahead: two events, whose costs must sum to the
    // single-ray walk's to the bit.
    hits.extend(plate(2, 0, 0.5, 0.75));
    let single = walk(&corridor(2.0, hits.clone()), &volumes);
    let walked = walk_disc(&point_disc(2.0, sample(Vec3::ZERO, hits)), &volumes, &laws).unwrap();

    assert_eq!(walked.events.len(), 2);
    assert_eq!(
        walked.events[0].entry_normal.to_array(),
        single.runs[0].entry_normal.to_array(),
        "r → 0, k = 1 must be the single-ray walk to the bit, not to a tolerance"
    );
    assert_eq!(walked.events[0].coverage, 1.0);
    let total: f32 = walked.events.iter().map(|event| event.cost).sum();
    assert_eq!(total.to_bits(), single.cost.to_bits());
}

/// Seam invisibility (§13.6) on the nastiest arrangement the review could build: three abutting
/// plates at non-binary coordinates, a fourth overlapping one of the seams, a fifth duplicating a
/// plate outright, a lower-factor volume buried across two of the seams, entity ids running
/// BACKWARDS through the stack, and every rotation and reversal of the hit list. All of it must be
/// byte-identical to one thick slab: an overlap is charged as its union — neither zero, as a serial
/// resolver charges it, nor twice — and the same steel claimed twice is charged once.
///
/// The factors are 997 and 311 — prime, not powers of two — so no arithmetic here is exact by
/// accident. What makes it come out identical is structural: canonical spans are cut only where the
/// union maximum changes, so three plates of one substance are ONE span and the seams never enter
/// the arithmetic at all.
#[test]
fn three_abutting_plates_are_byte_identical_to_one_slab_in_every_order() {
    let volumes = table(&[
        (7, 997.0),
        (5, 997.0),
        (3, 997.0),
        (13, 997.0),
        (17, 997.0),
        (11, 311.0),
    ]);
    let (a, b, c, d) = (0.137_f64, 0.291_f64, 0.447_8_f64, 0.601_3_f64);

    let one = walk(&corridor(2.0, plate(7, 0, a, d)), &volumes);

    let mut split = plate(7, 0, a, b);
    split.extend(plate(5, 0, b, c));
    split.extend(plate(3, 0, c, d));
    // An overlap across the first seam, and a full duplicate of the last plate.
    split.extend(plate(13, 0, 0.25, 0.35));
    split.extend(plate(17, 0, c, d));
    // A softer volume buried straight through two seams: more boundaries, same maximum.
    split.extend(plate(11, 0, 0.2, 0.5));

    for shift in 0..split.len() {
        let mut permuted = split.clone();
        permuted.rotate_left(shift);
        for reversed in [false, true] {
            if reversed {
                permuted.reverse();
            }
            let result = walk(&corridor(2.0, permuted.clone()), &volumes);
            assert_eq!(
                result.cost.to_bits(),
                one.cost.to_bits(),
                "shift {shift}, reversed {reversed}: {} vs {}",
                result.cost,
                one.cost
            );
            assert_eq!(result.spans, one.spans);
            assert_eq!(result.events, one.events);
        }
    }
}

/// ONE PLANE IS ONE EVENT, AT EVERY CALIBRE AND EVERY INCIDENCE.
///
/// The calibre/incidence cliff §13.5 anticipated, and codex MEASURED on 2026-08-07: with a fixed
/// 50 mm longitudinal ceiling, one planar surface split into THREE events for an 88 mm round at 80°
/// and for a 120 mm round at 75°. Nothing about the geometry changed between those and a head-on
/// hit; only the disc's spread along the ray did, and a constant cannot follow it.
///
/// Three events out of one plate is not a cosmetic defect. Each carries its own entrance read, so
/// the round is charged three entrance laws, offered three ricochet decisions and three contact
/// thicknesses, and throws spall three times, for a plate it crossed once.
///
/// The bound that holds is the disc's own reach, `2·r·tan(incidence)`: 0.50 m for the 88 at 80° and
/// 0.45 m for the 120 at 75°, both an order above the constant they were shattered by.
#[test]
fn one_plane_stays_one_event_across_the_calibre_incidence_cliff() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    // A whole disc laid on one plane: the axis plus the full ring, each meeting it where its own
    // ray does.
    let disc_on_one_plane = |radius: f32, incidence_deg: f32| {
        let incidence = incidence_deg.to_radians();
        let normal = Vec3::new(0.0, incidence.sin(), -incidence.cos());
        let frame = DiscFrame {
            u: Vec3::X,
            v: Vec3::Y,
        };
        // A 10 mm plate presents this much line of sight at that incidence. Thickness matters to
        // the defect, not just angle: a thick plate's chords still OVERLAP between adjacent ring
        // samples, so the fixed ceiling chained them anyway and the cliff hid. Ten millimetres is
        // where the chords part and the constant has to answer for itself — and it answered with
        // exactly the three events codex measured.
        let chord = 0.010 / incidence.cos();
        let slab = Slab::at(1, 0, 1.0, normal, chord);
        let samples = disc_offsets(&frame, radius, DEFAULT_RING)
            .into_iter()
            .map(|offset| sample(offset, slab.hits(offset, AXIS, 4.0, false)))
            .collect();
        DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 4.0,
            radius,
            frame,
            samples,
        }
    };

    for (caliber, incidence_deg) in [(0.088f32, 80.0f32), (0.120, 75.0)] {
        let radius = caliber * 0.5;
        let corridor = disc_on_one_plane(radius, incidence_deg);
        // The spread the constant could not follow: an order of magnitude past 50 mm.
        let spread = 2.0 * radius * incidence_deg.to_radians().tan();
        assert!(
            spread > 0.4,
            "{caliber} m at {incidence_deg}° spreads {spread} m along the ray",
        );

        let walked = walk_disc(&corridor, &volumes, &laws).expect("one plane resolves");
        assert_eq!(
            walked.events.len(),
            1,
            "{caliber} m at {incidence_deg}°: one plane is one crossing, not {}",
            walked.events.len(),
        );
        assert_eq!(
            walked.events[0].coverage, 1.0,
            "and the whole disc engaged it",
        );
        let chord = 0.010 / incidence_deg.to_radians().cos();
        assert!(
            (walked.events[0].cost - chord * 1000.0).abs() < 1.0,
            "and charged the plate's own chord: {}",
            walked.events[0].cost,
        );
    }
}

/// THE SEED CONTRACT'S OTHER FLOAT BOUNDARY.
///
/// `admit` already handles a face a hair BEHIND a corridor origin: seeded, the seed owns it;
/// unseeded, the ray is sitting on it and it lands at `t = 0`. Nothing handled the same face a hair
/// in FRONT while seeded — and that is the same physical situation with the rounding falling the
/// other way.
///
/// It is reachable, and not rarely. The restart `t` is computed from the AGGREGATE entrance plane
/// while each span's boundary came from that sample's OWN ray, so the two agree only to within
/// rounding; at oblique incidence, where the ring's crossings spread along the ray, a live 72°
/// crossing put them 1.4e-8 apart. Read as an exact comparison that hair decided between "the seed
/// owns this entry" and "the corridor does", they both claimed it, and `UnexpectedEntry` stopped an
/// 88 dead on a 20 mm plate it should have gone straight through.
///
/// So "ON the boundary" is a tolerance here, the same [`coincident`] the rest of the module uses.
#[test]
fn a_boundary_at_the_restart_belongs_to_the_corridor_not_the_seed() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let walked = walk(
        &RayCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 1.0,
            initial_presence: Vec::new(),
            hits: plate(1, 0, 0.20, 0.30),
        },
        &volumes,
    );
    let key = ShellKey {
        volume: volume(1),
        primitive: prim(0),
        shell: 0,
    };
    // A hair either side of the boundary is the boundary. Well inside the topology tolerance, and
    // an order above the 1.4e-8 the live crossing produced.
    let hair = 1.0e-7;

    for t in [0.20, 0.20 + hair, 0.20 - hair] {
        assert!(
            walked.inside_at(t, &laws).is_empty(),
            "an entry AT the restart is the new corridor's to process, not the seed's (t = {t})",
        );
    }
    for t in [0.30, 0.30 + hair, 0.30 - hair] {
        assert!(
            walked.inside_at(t, &laws).is_empty(),
            "the game's damage model owns an exit coincident with the restart as already left"
        );
    }
    {
        let t = 0.25;
        assert_eq!(
            walked.inside_at(t, &laws),
            vec![key],
            "a strict interior restart retains the shell until its exit (t = {t})",
        );
    }
    assert!(
        walked.inside_at(0.35, &laws).is_empty(),
        "and past the exit the ray is out",
    );
}

/// RING-ONLY CONTACT: the two OPPOSITE rim samples, and nothing between them.
///
/// Codex's production-layout probe, made permanent. An 88 at 80° meets a 10 mm plane, but its axis
/// and every intermediate sample thread an opening — only the two diametrically opposite rim samples
/// touch, 0.499 m apart along the ray. They are on ONE plane, so it is one crossing.
///
/// The full-disc cliff fixture cannot see this. There, the intermediate samples bridge the extremes
/// transitively in small steps, so a bound that is too tight for the diameter still yields one event
/// and the defect hides. Here there is exactly one pair, and it sits at the worst case a disc can
/// present — which is precisely where a bound cut to the worst case has no margin left. Codex
/// measured two events: DERIVED gap 0.441 m against a capped reach of 0.440 m, a valid contact
/// refused by a millimetre.
///
/// Under the residual relation the worst case is not a threshold at all. `−(d·n̄)/(axis·n̄)` predicts
/// 0.499 m for this pair, the runs are 0.499 m apart, and the residual is zero — the same answer it
/// gives for two samples a millimetre apart on the same plate.
#[test]
fn a_ring_only_contact_on_one_plane_is_one_event() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let radius = 0.044f32;
    let incidence = 80.0_f32.to_radians();
    let normal = Vec3::new(0.0, incidence.sin(), -incidence.cos());
    let frame = DiscFrame {
        u: Vec3::X,
        v: Vec3::Y,
    };
    let slab = Slab::at(1, 0, 1.0, normal, 0.010 / incidence.cos());

    // Sample 0 is the axis; ring sample k is at angle `TAU·k/12`. Indices 4 and 10 are the ±v
    // extremes — diametrically opposite, and the pair the plane spreads furthest along the ray.
    let touching = [4usize, 10];
    let offsets = disc_offsets(&frame, radius, DEFAULT_RING);
    let samples: Vec<SampleCorridor> = offsets
        .iter()
        .enumerate()
        .map(|(index, &offset)| {
            if touching.contains(&index) {
                sample(offset, slab.hits(offset, AXIS, 4.0, false))
            } else {
                // Through the opening: this ray meets nothing at all.
                sample(offset, Vec::new())
            }
        })
        .collect();

    let separation = (offsets[touching[1]] - offsets[touching[0]]).length();
    assert!(
        (separation - 2.0 * radius).abs() < 1.0e-6,
        "the pair really is diametrically opposite: {separation} m apart",
    );
    let spread = 2.0 * radius * incidence.tan();
    assert!(
        (spread - 0.499).abs() < 1.0e-3,
        "and one plane spreads them {spread} m along the ray",
    );

    let walked = walk_disc(
        &DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length: 4.0,
            radius,
            frame,
            samples,
        },
        &volumes,
        &laws,
    )
    .expect("one plane resolves");

    assert_eq!(
        walked.events.len(),
        1,
        "two rim samples on ONE plane are one crossing, {spread} m apart or not",
    );
    assert!(
        (walked.events[0].coverage - 2.0 / 13.0).abs() < 1.0e-6,
        "and it engaged exactly the two samples that touched: {}",
        walked.events[0].coverage,
    );
}

// -------------------------------------------------------------------------------------------
// §13.7 — several closed shells inside ONE primitive
// -------------------------------------------------------------------------------------------
//
// The road wheels are the standing precedent: bodies and axle authored as one MildSteel primitive.
// A ray through one meets `enter, enter, exit, exit`, and the §13.6 fuzzer measured 0.47% of a
// million rays failing closed on exactly that shape — the sixteen wheels, `Hull_Rear` and
// `Turret_Cupola`. These state what the three arrangements must resolve to.

/// Shells of one primitive that overlap — `enter, enter, exit, exit` — are one presence, one run,
/// charged once, whether one is NESTED inside the other (the wheel) or the second starts 92 mm into
/// the first. Presence is presence: §13.2 takes `max(factor)` over what is present, and a primitive
/// cannot be more present for being doubly so — the same answer the per-ENTITY union gives when
/// two primitives of one volume overlap.
#[test]
fn overlapping_shells_in_one_primitive_are_one_presence() {
    let volumes = table(&[(1, 1000.0)]);

    // Outer shell [0.20, 0.60); inner shell 3 mm inside it, entirely contained.
    let mut hits = shell_plate(1, 0, 0, 0.20, 0.60);
    hits.extend(shell_plate(1, 0, 1, 0.203, 0.597));
    let walked = walk(&corridor(4.0, hits), &volumes);
    assert_eq!(walked.runs.len(), 1);
    assert_eq!(walked.presence.len(), 1, "one entity presence, not two");
    assert_eq!(walked.presence[0].spans, vec![(0.20, 0.60)]);
    // Not a byte assertion: these distances are not binary-exact, so the tolerance is arithmetic
    // noise, four orders below the 394 reference-mm a double charge would add.
    assert!(
        (walked.cost - 0.40 * 1000.0).abs() < 1.0e-3,
        "{}",
        walked.cost
    );

    let mut hits = shell_plate(1, 0, 0, 0.20, 0.40);
    hits.extend(shell_plate(1, 0, 1, 0.292, 0.50));
    let walked = walk(&corridor(4.0, hits), &volumes);

    assert_eq!(walked.runs.len(), 1);
    assert_eq!(walked.presence[0].spans, vec![(0.20, 0.50)]);
    // The 108 mm the two shells share is charged once. Summing would give 0.30 + 0.108.
    assert!(
        (walked.cost - 0.30 * 1000.0).abs() < 1.0e-3,
        "{}",
        walked.cost
    );
}

/// DISJOINT shells 92 mm apart in one primitive are TWO crossings, because that is what the
/// association law says — 92 mm of air is not a weld, whoever authored the two shells.
///
/// Legalizing multi-shell primitives is about the PAIRING, and it must not become a licence to merge:
/// two events here, two entrance reads, two exits.
#[test]
fn disjoint_shells_in_one_primitive_are_still_two_crossings() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let mut hits = shell_plate(1, 0, 0, 0.20, 0.30);
    hits.extend(shell_plate(1, 0, 1, 0.392, 0.50));
    assert!(
        0.092 > laws.weld_max_lookahead,
        "the gap is past the lookahead, so no weld can even be looked for",
    );
    let walked = walk(&corridor(4.0, hits), &volumes);

    assert_eq!(walked.runs.len(), 2, "92 mm of air is two crossings");
    assert_eq!(
        walked.presence[0].spans,
        vec![(0.20, 0.30), (0.392, 0.50)],
        "two separate presences of the one primitive",
    );
    assert!(
        (walked.cost - (0.10 + 0.108) * 1000.0).abs() < 1.0e-3,
        "{}",
        walked.cost
    );
}

/// §13.6 IDEMPOTENCE, on the shape that made depth counting necessary. A duplicated shell coincides
/// face-for-face with the original, so the topology reduction collapses it before the field ever
/// sees it: depth two and depth one are the same presence, and the walk is bit-identical.
#[test]
fn a_duplicated_shell_in_one_primitive_changes_nothing() {
    let volumes = table(&[(1, 1000.0)]);
    let once = walk(&corridor(4.0, plate(1, 0, 0.25, 0.75)), &volumes);
    let mut doubled = shell_plate(1, 0, 0, 0.25, 0.75);
    doubled.extend(shell_plate(1, 0, 1, 0.25, 0.75));
    let twice = walk(&corridor(4.0, doubled), &volumes);

    assert_eq!(
        once.cost.to_bits(),
        twice.cost.to_bits(),
        "bit-identical cost"
    );
    assert_eq!(once.spans, twice.spans);
    assert_eq!(once.presence, twice.presence);
    assert_eq!(once.events, twice.events);
    // The second shell IS reported — it is real geometry, and the seed contract needs its identity.
    // What it does not do is charge, deposit or fire anything twice.
    assert_eq!(twice.shells.len(), 2);
}

/// TWO SHELLS AT ONE CORNER KEEP THEIR OWN CHORDS.
///
/// The faces meeting at one geometric point do not share a `t`: each comes from its own triangle's
/// plane, so the surfaces around a corner between two abutting shards arrive spread over several
/// ULP. MEASURED on the bound Tiger (seed 7, ray 3412876, two shards of `Wheel_R_0`): four faces at
/// 8.5646715 / 8.5646725 / 8.5646753 / 8.5646763, a spread of 4.8 µm against a 4.4 µm window.
///
/// Reduced by tolerance, that spread is one boundary and both shards read entry-AND-exit — which
/// is where a whole shard could be declined. With surface identity there is nothing to reduce: each
/// shell's own two faces bound its own chord, and the shard the ray only brushes is charged for
/// exactly the microns it brushes, reports its own presence, and fires its own boundary. Nothing
/// here is a special case.
#[test]
fn two_shells_at_one_corner_keep_their_own_chords() {
    let volumes = table(&[(1, 1000.0), (2, 1200.0)]);
    let (near, far) = (Vec3::new(0.1, 0.0, -1.0), Vec3::new(-0.1, 0.0, -1.0));
    let mut hits = Vec::new();
    // The shard the ray genuinely crosses, from well before the corner to well after it.
    hits.extend(oblique_plate(1, 1, 0, 8.371_457, 8.754_433, near, -near));
    // Its own second shell, opening and closing INSIDE the corner.
    hits.extend(oblique_plate(1, 1, 1, 8.5646715, 8.564_675, near, -far));
    // The abutting shard, brushed between two of the corner's faces.
    hits.extend(oblique_plate(2, 2, 0, 8.5646715, 8.564_676, far, -near));

    let walked = walk_ray(0, &corridor(14.0, hits), &volumes, &WalkLaws::default())
        .expect("a corner resolves");
    assert_eq!(
        walked.runs.len(),
        1,
        "one crossing, not one per corner face: {:#?}",
        walked.runs
    );

    let crossed = walked
        .presence
        .iter()
        .find(|presence| presence.entity == volume(1))
        .expect("the crossed shard is present");
    assert!(
        crossed.chord >= 8.754_433 - 8.371_457,
        "chord {} lost the plate itself",
        crossed.chord,
    );
    // The brushed shard is charged for its own microns, at its own factor — the harder of the two,
    // so the charge is visible in the total rather than hidden under the crossing's factor.
    let brushed = walked
        .presence
        .iter()
        .find(|presence| presence.entity == volume(2))
        .expect("the brushed shard is present too");
    assert_eq!(brushed.chord, (8.564_676_f64 - 8.5646715_f64) as f32);
    let plate = 1000.0 * (8.754_433 - 8.371_457);
    assert!(
        walked.cost > plate,
        "cost {} declined the corner the brushed shard bounds",
        walked.cost,
    );
    assert!(
        walked.cost <= plate + 1200.0 * brushed.chord,
        "cost {} charged more than the crossing plus the brush",
        walked.cost,
    );
}

// ---------------------------------------------------------------------------------------------
// Surface identity: what one shell's claims may and may not collapse into
// ---------------------------------------------------------------------------------------------

/// `t` moved by `steps` f32 ULP — the finest perturbation an f32 POSITION can express at that
/// distance, and the scale the topology window is written against. The walk's own parameter is
/// wider, so this is a fixture scale rather than a resolution limit.
fn ulps(t: f32, steps: i32) -> f64 {
    f32::from_bits((t.to_bits() as i32 + steps) as u32) as f64
}

/// TWO TRIANGLES CLAIMING ONE CROSSING ARE ONE CROSSING — AND TWO CONTACTS ARE TWO.
///
/// `collect::cross_triangle` deliberately lets BOTH triangles incident on a shared edge claim a ray
/// that runs through it — a duplicate is recoverable, a dropped crossing is not. They name the same
/// welded edge, so they are one entry. Raw multiplicity is not surface multiplicity, and the
/// contact is what says so — not how close their `t` happen to be. The same holds for a vertex fan
/// whose faces disagree on normal, and for the exit face's fan.
#[test]
fn duplicate_claims_of_one_contact_are_one_entry() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let mut hits = plate(1, 1, 1.0, 1.5);
    hits[0].contact = Contact::Edge(4, 9);
    // The entry face's second incident triangle: the same edge, so the same crossing.
    hits.push(FaceHit {
        volume: volume(1),
        primitive: prim(1),
        shell: 0,
        contact: Contact::Edge(4, 9),
        triangle: 77,
        t: 1.0,
        true_normal: -AXIS,
        entering: true,
    });
    let walked = walk_ray(0, &corridor(2.0, hits), &volumes, &laws)
        .expect("a duplicated entry claim is one entry");

    assert_eq!(walked.runs.len(), 1, "one crossing: {:#?}", walked.runs);
    assert_eq!(walked.shells[0].spans, vec![(1.0, 1.5)]);

    // A shared VERTEX: three faces at one `t` with differing normals.
    let mut hits = plate(1, 1, 1.0, 1.5);
    hits.remove(0);
    for (index, normal) in [
        Vec3::new(-0.2, 0.1, -1.0),
        Vec3::new(0.3, -0.2, -1.0),
        Vec3::new(0.0, 0.4, -1.0),
    ]
    .into_iter()
    .enumerate()
    {
        hits.push(FaceHit {
            volume: volume(1),
            primitive: prim(1),
            shell: 0,
            contact: Contact::Vertex(4),
            triangle: 50 + index as u32,
            t: 1.0,
            true_normal: normal.normalize(),
            entering: AXIS.dot(normal) < 0.0,
        });
    }
    let walked = walk_ray(0, &corridor(2.0, hits), &volumes, &laws)
        .expect("a vertex fan of entry claims is one entry");
    assert_eq!(walked.runs.len(), 1, "one crossing: {:#?}", walked.runs);
    assert_eq!(walked.cost, 500.0);

    // The exit side: both triangles of the exit face claim the edge they share.
    let mut hits = plate(1, 1, 1.0, 1.5);
    hits[1].contact = Contact::Edge(11, 12);
    hits.push(FaceHit {
        volume: volume(1),
        primitive: prim(1),
        shell: 0,
        contact: Contact::Edge(11, 12),
        triangle: 78,
        t: 1.5,
        true_normal: AXIS,
        entering: false,
    });
    let walked = walk_ray(0, &corridor(2.0, hits), &volumes, &laws)
        .expect("a duplicated exit claim is one exit");
    assert_eq!(walked.runs.len(), 1, "one crossing: {:#?}", walked.runs);
    assert_eq!(walked.shells[0].spans, vec![(1.0, 1.5)]);

    // A THIRD claim two ULP downrange naming a DIFFERENT feature is a different crossing, and a
    // second entry of a certified shell is a broken certificate — named, never counted as depth.
    let mut hits = plate(1, 1, 1.0, 1.5);
    hits.push(FaceHit {
        volume: volume(1),
        primitive: prim(1),
        shell: 0,
        contact: Contact::Face(77),
        triangle: 77,
        t: ulps(1.0, 2),
        true_normal: -AXIS,
        entering: true,
    });
    assert!(matches!(
        walk_ray(0, &corridor(2.0, hits), &volumes, &laws),
        Err(WalkError::UnexpectedEntry { .. })
    ));
}

/// A CORNER BRUSH IS A TANGENT, AND A TANGENT BOUNDS NOTHING — IN EITHER TRIANGLE ORDER.
///
/// The corner of a box, as the shared-vertex fan really reports it: several faces of one shell name
/// the same welded vertex, and they disagree about which way the ray is going, because the ray
/// meets that vertex and leaves on the side it came from. Disagreement IS the tangent — no interval,
/// no cost, no event — and it is a property of the fan, not of the order the exporter numbered its
/// triangles in. An exact edge tangent is the same fan on an edge: a fabricated zero-length
/// interval there would grow a spurious entrance/exit event pair out of no steel at all.
#[test]
fn a_corner_brush_is_a_tangent_in_either_triangle_order() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let brush = |contact: Contact, exit_first: bool| {
        let (a, b) = if exit_first { (7u32, 9u32) } else { (9, 7) };
        vec![
            FaceHit {
                volume: volume(1),
                primitive: prim(1),
                shell: 0,
                contact,
                triangle: a,
                t: 1.0,
                true_normal: AXIS,
                entering: false,
            },
            FaceHit {
                volume: volume(1),
                primitive: prim(1),
                shell: 0,
                contact,
                triangle: b,
                t: 1.0,
                true_normal: -AXIS,
                entering: true,
            },
        ]
    };
    for contact in [Contact::Vertex(3), Contact::Edge(2, 5)] {
        let exit_first = walk_ray(0, &corridor(2.0, brush(contact, true)), &volumes, &laws)
            .expect("the brush resolves in either order");
        let entry_first = walk_ray(0, &corridor(2.0, brush(contact, false)), &volumes, &laws)
            .expect("the brush resolves in either order");

        assert_eq!(exit_first, entry_first, "{contact:?}: the walk is the same");
        assert!(
            exit_first.runs.is_empty() && exit_first.events.is_empty(),
            "a brushed {contact:?} bounds nothing: {exit_first:#?}",
        );
        assert_eq!(exit_first.cost, 0.0);
    }
}

/// A CHORD THINNER THAN ONE f32 ULP IS ORDINARY MATERIAL, CHARGED.
///
/// The corner clip whose chord shrinks continuously toward zero is the ordinary way to get two
/// contacts of one shell whose public `f32` values are the same bits. They are still two contacts,
/// the material between them is still real, and the exact parameter still separates them — so the
/// pair is an ordinary tiny traversal with its own entrance, its own exit and `chord × factor` of
/// cost. MEASURED on the bound Tiger (seed 42, ray 93162, `Commander_Cupola`): a 0.32 nm chord whose
/// two ends both print as 8.8448.
///
/// There is no threshold below which a crossing stops being one: a chord this thin is charged, so
/// any erase tolerance on short chords or on shells thinner than the topology window fails here.
#[test]
fn a_chord_below_one_f32_ulp_is_charged_like_any_other() {
    let volumes = table(&[(1, 1000.0)]);
    let enter = 8.844_806_671_142_578_f64;
    let exit = enter + 3.2e-10;
    assert_eq!(
        (enter as f32).to_bits(),
        (exit as f32).to_bits(),
        "the fixture only proves something if the two ends collide in f32",
    );

    let walked = walk_ray(
        0,
        &corridor(14.0, plate(1, 1, enter, exit)),
        &volumes,
        &WalkLaws::default(),
    )
    .expect("a sub-ULP chord is material, not a refusal");

    assert_eq!(
        walked
            .events
            .iter()
            .map(|event| (event.kind, event.t))
            .collect::<Vec<_>>(),
        vec![(BoundaryKind::Entrance, enter), (BoundaryKind::Exit, exit)],
        "an entrance and an exit at the canonical parameters: {:#?}",
        walked.events,
    );
    assert_eq!(walked.presence[0].chord, (exit - enter) as f32);
    assert_eq!(walked.cost, (1000.0 * (exit - enter)) as f32);
}

/// The game's damage model orders tied features by the symbolic outside/inside side, never
/// arrival order. A tangent has zero limiting chord; an inside touch keeps its surrounding chord.
#[test]
fn tied_contacts_have_one_symbolic_order() {
    let volumes = table(&[(1, 1000.0)]);
    for inside in [false, true] {
        let mut hits = plate(1, 1, 1.0, 1.0);
        if inside {
            hits.extend(plate(1, 1, 0.5, 1.5));
        }
        let mut expected = None;
        for reverse in [false, true] {
            let mut hits = hits.clone();
            // Distinct contacts even when the surrounding interval is present (fixture data).
            for (i, hit) in hits.iter_mut().enumerate() {
                hit.contact = Contact::Face(i as u32);
            }
            if reverse {
                hits.reverse();
            }
            let walked = walk(&corridor(2.0, hits.clone()), &volumes);
            assert_eq!(walked.cost, if inside { 1000.0 } else { 0.0 });
            let witnessed =
                witness_spans(0, 2.0, &hits).expect("the witness uses the same symbolic order");
            let result = (walked.spans, witnessed);
            if let Some(expected) = &expected {
                assert_eq!(&result, expected);
            } else {
                expected = Some(result);
            }
        }
    }
}

/// PAIRING ORDER IS THE PARAMETER'S, NOT THE HIT LIST'S.
///
/// A sub-ULP pair is exactly where an arrival-order tie-break would decide the answer: rounded to
/// f32 the two ends are one value, so any rule reading `t` at that width sees a tie and takes
/// whichever claim the collector happened to push first. The exact parameter has no tie, so the
/// shell is entered and then left however the list arrives.
#[test]
fn a_sub_ulp_pair_orders_on_the_parameter_not_the_hit_list() {
    let volumes = table(&[(1, 1000.0)]);
    let enter = 6.871_579_170_227_051_f64;
    let exit = enter + 2.0e-9;
    let mut reversed = plate(1, 1, enter, exit);
    reversed.reverse();

    let walked = walk_ray(0, &corridor(14.0, reversed), &volumes, &WalkLaws::default())
        .expect("the pair is an entry then an exit, whatever order it arrives in");

    assert_eq!(walked.shells[0].spans, vec![(enter, exit)]);
    assert_eq!(walked.cost, (1000.0 * (exit - enter)) as f32);
}

/// A SEED CARRIES EVERY SHELL, NOT EVERY PRIMITIVE.
///
/// A corridor restarting inside two shells of one primitive that declared one presence meets two
/// exits and underflows. The seed is per shell, so the restart is a lookup on rays already walked.
#[test]
fn a_restart_seeds_each_shell_of_one_primitive_separately() {
    let volumes = table(&[(1, 1000.0)]);
    let laws = WalkLaws::default();
    let mut hits = shell_plate(1, 0, 0, 0.25, 1.25);
    hits.extend(shell_plate(1, 0, 1, 0.30, 1.10));
    let walked = walk(&corridor(2.0, hits), &volumes);

    let inside = walked.inside_at(0.5, &laws);
    assert_eq!(
        inside,
        vec![
            ShellKey {
                volume: volume(1),
                primitive: prim(0),
                shell: 0,
            },
            ShellKey {
                volume: volume(1),
                primitive: prim(0),
                shell: 1,
            },
        ],
        "both shells are named: {inside:?}",
    );

    // And a corridor seeded with them closes; seeded with only one, the other's exit is loud.
    let exits = || {
        vec![
            shell_plate(1, 0, 0, -1.0, 0.75).remove(1),
            shell_plate(1, 0, 1, -1.0, 0.60).remove(1),
        ]
    };
    let mut resumed = corridor(2.0, exits());
    resumed.initial_presence = inside.clone();
    walk_ray(0, &resumed, &volumes, &laws).expect("both seeded shells close");

    let mut half = corridor(2.0, exits());
    half.initial_presence = vec![inside[0]];
    assert!(matches!(
        walk_ray(0, &half, &volumes, &laws),
        Err(WalkError::UnexpectedExit { .. })
    ));
}

/// SURFACE IDENTITY NEVER CHARGES LESS THAN THE EXACT UNION FIELD.
///
/// Four hundred randomised fields of six overlapping plates, drawn onto a lattice of hot spots a
/// few ULP wide so their boundaries pile up inside the finest distinction the corridor can express.
///
/// TWO FAMILIES. The first two hundred cases are centimetres thick — four orders above the lattice
/// — so the risk is a boundary going missing between neighbours. The second two hundred are one to
/// eight ULP thick, so every plate is a chord at the very limit of representability and the whole
/// charge rests on those chords surviving as chords.
///
/// The reference is `∫ max(factor) dt` over the intervals as authored, and the walk's own cost must
/// match it: with pairing per surface there is no reduction left to over- or under-charge with.
#[test]
fn surface_identity_never_charges_less_than_the_exact_union_field() {
    let factors = [1000.0f32, 800.0, 600.0, 1200.0];
    let volumes = table(&[
        (1, factors[0]),
        (2, factors[1]),
        (3, factors[2]),
        (4, factors[3]),
    ]);
    let mut state = 0x2026_0809_u64;
    let mut rng = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as u32
    };

    for case in 0..400 {
        // The second family: every plate thinner than the window it lives in.
        let sub_window = case >= 200;
        let mut hits = Vec::new();
        let mut authored: Vec<(f64, f64, f32)> = Vec::new();
        for p in 0..6u32 {
            let vol = 1 + p % 4;
            let enter = ulps(1.0 + (rng() % 5) as f32 * 2.0e-5, (rng() % 24) as i32 - 12);
            let exit = if sub_window {
                ulps(enter as f32, 1 + (rng() % 8) as i32)
            } else {
                ulps(1.05 + (rng() % 5) as f32 * 2.0e-5, (rng() % 24) as i32 - 12)
            };
            if sub_window {
                assert!(
                    exit > enter,
                    "case {case}: a sub-ULP family case must still bound a positive chord",
                );
            }
            hits.extend(plate(vol, p, enter, exit));
            authored.push((enter, exit, factors[(vol - 1) as usize]));
        }
        let walked = walk_ray(0, &corridor(2.0, hits), &volumes, &WalkLaws::default())
            .unwrap_or_else(|error| panic!("case {case}: {error:?}"));

        let mut edges: Vec<f64> = authored.iter().flat_map(|(a, b, _)| [*a, *b]).collect();
        edges.sort_by(f64::total_cmp);
        edges.dedup();
        let mut truth = 0.0f64;
        for pair in edges.windows(2) {
            let (lo, hi) = (pair[0], pair[1]);
            let mid = 0.5 * (lo + hi);
            let factor = authored
                .iter()
                .filter(|(a, b, _)| *a <= mid && mid < *b)
                .fold(0.0f32, |max, (_, _, factor)| max.max(*factor));
            truth += factor as f64 * (hi - lo);
        }

        assert!(
            walked.cost as f64 >= truth * (1.0 - 1.0e-6),
            "case {case}: charged {} against an authored {truth}",
            walked.cost,
        );
        // And the other side of it: nothing over-charges either.
        assert!(
            walked.cost as f64 <= truth + 0.1,
            "case {case}: charged {} against an authored {truth}",
            walked.cost,
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Ordered encounters
// ---------------------------------------------------------------------------------------------

/// Each sample reports its materials IN ORDER, with identity, gaps and overlaps intact: an overlap
/// of two substances lists both, and nothing is reduced to one factor.
#[test]
fn layers_report_every_volume_in_order_with_gaps_and_overlaps() {
    let volumes = table(&[(1, 1000.0), (2, 900.0), (3, 10.0), (4, 1000.0)]);
    let mut hits = plate(1, 0, 0.25, 0.5);
    hits.extend(plate(2, 0, 0.5, 0.75));
    hits.extend(plate(3, 0, 1.0, 1.25));
    hits.extend(plate(4, 0, 1.125, 1.5));
    let walked = walk(&corridor(2.0, hits), &volumes);
    let layers: Vec<(f64, f64, Vec<u32>)> = walked
        .layers
        .iter()
        .map(|layer| {
            let mut present: Vec<u32> = layer
                .present
                .iter()
                .map(|presence| {
                    (1..=4)
                        .find(|index| volume(*index) == presence.volume)
                        .expect("a fixture volume")
                })
                .collect();
            present.sort();
            (layer.start, layer.end, present)
        })
        .collect();
    assert_eq!(
        layers,
        vec![
            (0.0, 0.25, vec![]),
            (0.25, 0.5, vec![1]),
            (0.5, 0.75, vec![2]),
            (0.75, 1.0, vec![]),
            (1.0, 1.125, vec![3]),
            (1.125, 1.25, vec![3, 4]),
            (1.25, 1.5, vec![4]),
            (1.5, 2.0, vec![]),
        ]
    );
    let mut both = vec![SubstanceId::fixture(1000.0), SubstanceId::fixture(10.0)];
    both.sort();
    assert_eq!(
        walked.layers[5].substances(),
        both,
        "an overlap keeps both substances"
    );
}

/// Plates of one substance in contact are ONE plate: the boundary between them is not an
/// interface. Two substances of equal factor in contact are two plates, and the boundary between
/// them is one.
#[test]
fn an_interface_is_a_change_of_substance_never_of_volume_alone() {
    // Fixture data: a second substance id at the first one's factor.
    let other = VolumeMaterial {
        substance: SubstanceId::fixture(999.0),
        ..VolumeMaterial::fixture(1000.0)
    };
    let interfaces = |second: VolumeMaterial| {
        let volumes = VolumeTable::new([
            (volume(1), VolumeMaterial::fixture(1000.0)),
            (volume(2), second),
        ]);
        let mut hits = plate(1, 0, 0.25, 0.5);
        hits.extend(plate(2, 0, 0.5, 0.75));
        let walked = walk_disc(
            &point_disc(2.0, sample(Vec3::ZERO, hits)),
            &volumes,
            &WalkLaws::default(),
        )
        .unwrap();
        assert_eq!(walked.events.len(), 1);
        walked.events[0]
            .encounters
            .iter()
            .map(|encounter| (encounter.start, encounter.end, encounter.interface))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        interfaces(VolumeMaterial::fixture(1000.0)),
        vec![(0.25, 0.5, true), (0.5, 0.75, false)]
    );
    assert_eq!(
        interfaces(other),
        vec![(0.25, 0.5, true), (0.5, 0.75, true)]
    );
}

/// What the scalar path decided for one transit: the round's residual or rest point, and the
/// per-entity `(chord, cost)` deposits.
struct ScalarOutcome {
    /// The whole crossing's charged cost (reference-mm).
    total: f64,
    embed: Option<f64>,
    cost_spent: f32,
    residual: f32,
    deposits: BTreeMap<Entity, (f64, f64)>,
}

/// THE SCALAR ORACLE: the disc-mean cumulative cost profile, its inverse at the capability, the
/// residual speed by the capability law's inverse, and the per-entity deposits clipped at the
/// stop — the arithmetic the mechanism replaced, restated here as the equivalence reference.
/// Reads only the walk's spans, runs and presence, never the encounters. Valid for a transit with
/// one crossing.
fn scalar_outcome(
    transit: &DiscWalk,
    request: &TransitRequest,
    body: super::super::RoundBody,
    capability: f32,
) -> ScalarOutcome {
    assert_eq!(transit.events.len(), 1, "the oracle reads one crossing");
    let event = &transit.events[0];
    let k = transit.samples() as f64;
    let (start, end) = (event.start, event.end);
    let mut breaks: Vec<f64> = vec![start, end];
    for walk in &transit.walks {
        for run in &walk.runs {
            for span in &walk.spans {
                if span.end > run.start && span.start < run.end {
                    breaks.push(span.start);
                    breaks.push(span.end);
                }
            }
        }
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup();
    breaks.retain(|t| *t >= start && *t <= end);
    let charge = request.entrance.resistance_charge;
    let mut cumulative = vec![0.0f64];
    for window in breaks.windows(2) {
        let (a, b) = (window[0], window[1]);
        let mid = 0.5 * (a + b);
        let mut slope = 0.0f64;
        for walk in &transit.walks {
            if !walk
                .runs
                .iter()
                .any(|run| run.start <= mid && mid < run.end)
            {
                continue;
            }
            if let Some(span) = walk.spans.iter().find(|s| s.start <= mid && mid < s.end) {
                slope += span.factor as f64;
            }
        }
        let last = *cumulative.last().unwrap();
        cumulative.push(last + (b - a) * slope / k);
    }
    let cumulative: Vec<f64> = cumulative.iter().map(|c| c * charge).collect();
    let total = *cumulative.last().unwrap();
    let budget = capability as f64;
    let embed = (budget < total).then(|| {
        let index = (1..breaks.len())
            .find(|&index| cumulative[index] > budget)
            .expect("the budget falls short of the total");
        let slice = cumulative[index] - cumulative[index - 1];
        if slice <= 0.0 {
            return breaks[index - 1];
        }
        let share = (budget - cumulative[index - 1]) / slice;
        breaks[index - 1] + (breaks[index] - breaks[index - 1]) * share
    });
    let (cost_spent, cut) = match embed {
        Some(t) => (capability.min(total as f32), t),
        None => (total as f32, end),
    };
    let residual = match embed {
        Some(_) => 0.0,
        None => super::super::speed_for(body, (capability - cost_spent).max(0.0)),
    };
    let mut deposits: BTreeMap<Entity, (f64, f64)> = BTreeMap::new();
    for walk in &transit.walks {
        let (Some(first), Some(last)) = (walk.runs.first(), walk.runs.last()) else {
            continue;
        };
        for presence in &walk.presence {
            for (a, b) in &presence.spans {
                let (a, b) = (a.max(first.start), b.min(last.end));
                if b <= a {
                    continue;
                }
                let chord = (b.min(cut) - a).max(0.0) / k * charge;
                let slot = deposits.entry(presence.entity).or_insert((0.0, 0.0));
                slot.0 += chord;
                slot.1 += chord * presence.factor as f64;
            }
        }
    }
    deposits.retain(|_, (chord, _)| *chord > 0.0);
    ScalarOutcome {
        total,
        embed,
        cost_spent,
        residual,
        deposits,
    }
}

/// REFERENCE STEEL ALONE, THE MECHANISM IS THE SCALAR LAW. On randomized stacks of reference-steel
/// plates — abutting, overlapping, at random obliquity, with every slope charge — and random
/// capabilities, the solid-shot mechanism advancing through the ordered encounters matches the
/// scalar path ([`scalar_outcome`]) to float precision: the same verdict, the rest point, the
/// residual speed, the reference-mm spent and every deposit's chord and cost; and the deposits'
/// doses sum to the energy the round lost. Every number is fixture data.
///
/// Every case is accounted for. A case is not compared in exactly two classes: the entrance
/// decides no transit (a ricochet: neither path advances anything), or the crossing's cost lies
/// within the scalar path's own readout rounding of the round's capability, where that rounding
/// alone decides the verdict.
#[test]
fn the_mechanism_matches_the_scalar_law_on_reference_steel() {
    let laws = WalkLaws::default();
    let shot = Shot {
        contact: crate::rounds::ContactPreset::fixture(),
        ..AP_88
    };
    let (round, _) = solid(1.0);
    let body = round.body();
    let mut state = 0x2026_1012_u64;
    let mut unit = move || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let (mut compared, mut ricochets, mut knife_edges) = (0, 0, 0);
    let mut embeds = 0;
    let (scale, inertia) = body.terms();
    // The capability law's inverse in f64: the speed carrying `readout` reference-mm.
    let speed_at = |readout: f64| ((readout / (1000.0 * scale)).exp_m1() / inertia).sqrt();
    for case in 0..400 {
        let tilt = (unit() * 60.0).to_radians() as f32;
        let normal = Vec3::new(0.0, tilt.sin(), -tilt.cos());
        let plates = 1 + (unit() * 4.0) as u32;
        let mut slabs = Vec::new();
        let mut volumes = Vec::new();
        let mut front = 0.5f32;
        for plate in 0..plates {
            let chord = (0.005 + unit() * 0.145) as f32;
            slabs.push(Slab::at(plate + 1, plate, front, normal, chord));
            volumes.push((plate + 1, 1000.0));
            // Abutting, or overlapping the next plate by up to half this one.
            front += chord * (1.0 - (unit() * 0.5) as f32 * (unit() < 0.5) as u32 as f32);
        }
        let volumes = table(&volumes);
        let entrance = walk_disc(&entrance_disc(&slabs, 3.0), &volumes, &laws).unwrap();
        let Begin::Transit(request) = begin(&entrance, &shot, &laws).unwrap() else {
            ricochets += 1;
            continue;
        };
        let transit = walk_disc(&transit_disc(&request, &slabs, 3.0), &volumes, &laws).unwrap();
        // Abutting or overlapping plates are one crossing by construction of the fixture.
        assert_eq!(transit.events.len(), 1, "case {case}: one crossing");
        // Half the cases near the crossing's own cost, so rests inside every kind of crossing
        // (sloped ones included) are drawn, not just perforations.
        let total = scalar_outcome(&transit, &request, body, 0.0).total;
        let requested = if case % 2 == 0 {
            (1.0 + unit() * 400.0) as f32
        } else {
            (total * (0.05 + unit() * 1.2)).max(0.1) as f32
        };
        let (round, state) = solid(requested);
        let capability = super::super::capability(body, state.speed as f32);
        let old = scalar_outcome(&transit, &request, body, capability);
        // THE KNIFE EDGE. The scalar path budgets the f32 readout `capability`; the mechanism
        // advances the f64 state whose exact readout is `exact`. They differ by the readout's own
        // rounding, at most half an f32 ULP (2⁻²⁴ relative, DERIVED). A crossing whose cost lies
        // within that difference of the readout is decided by the rounding alone. The f64 term
        // bounds the two paths' f64 arithmetic (each well under 100 roundings of 2⁻⁵³ relative,
        // DERIVED ~1e-14), so a case outside the band has one verdict on both paths.
        let exact = round.reference_mm(state);
        let band = (capability as f64 - exact).abs() + 1.0e-12 * exact;
        if (capability as f64 - total).abs() <= band {
            knife_edges += 1;
            continue;
        }
        let new = finish(
            &transit,
            &request,
            &round,
            state,
            &Limits { rest: 0.0 },
            round.body().mass,
        )
        .unwrap();
        compared += 1;
        embeds += old.embed.is_some() as u32;
        let tolerance = |value: f64| 1.0e-5 * (1.0 + value.abs());
        match (new.outcome, old.embed) {
            (Outcome::Embedded { t, .. }, Some(at)) => {
                assert!(
                    (t as f64 - at).abs() < 1.0e-6,
                    "case {case}: rest at {t} against {at}"
                );
                assert_eq!(new.state.speed, 0.0, "case {case}: at rest");
            }
            (Outcome::Perforated { .. }, None) => {
                // The scalar residual is the readout left, `capability − cost_spent`, in f32: each
                // of the two and their difference rounds by at most half an f32 ULP of the
                // capability. The residual SPEED must lie in the speed interval that readout bound
                // spans (DERIVED, three half-ULPs), however steep the inverse is near exhaustion.
                let left = capability as f64 - old.cost_spent as f64;
                let slack = 1.5 * f32::EPSILON as f64 * capability as f64;
                let (low, high) = (speed_at((left - slack).max(0.0)), speed_at(left + slack));
                assert!(
                    (low..=high).contains(&new.state.speed),
                    "case {case}: residual speed {} outside [{low}, {high}] (scalar {})",
                    new.state.speed,
                    old.residual
                );
                // The scalar residual is the same interval's speed, cast once to f32.
                let cast = 0.5 * f32::EPSILON as f64;
                assert!(
                    (low * (1.0 - cast)..=high * (1.0 + cast)).contains(&(old.residual as f64)),
                    "case {case}: scalar residual {} outside [{low}, {high}]",
                    old.residual
                );
            }
            (outcome, embed) => {
                panic!("case {case}: {outcome:?} against a scalar rest at {embed:?}")
            }
        }
        assert!(
            ((new.cost_spent - old.cost_spent) as f64).abs() < tolerance(capability as f64),
            "case {case}: spent {} against {}",
            new.cost_spent,
            old.cost_spent
        );
        let deposits: BTreeMap<Entity, (f64, f64)> = new
            .deposits
            .iter()
            .map(|line| &line.dose)
            .map(|deposit| match deposit.source {
                DoseSource::Line { chord, cost } => (deposit.address, (chord as f64, cost as f64)),
                DoseSource::Field { .. } => panic!("case {case}: a field dose on the line"),
            })
            .collect();
        assert_eq!(
            deposits.keys().collect::<Vec<_>>(),
            old.deposits.keys().collect::<Vec<_>>(),
            "case {case}: the same volumes are dosed"
        );
        for (entity, (chord, cost)) in &deposits {
            let (old_chord, old_cost) = old.deposits[entity];
            assert!(
                (chord - old_chord).abs() < 1.0e-6 && (cost - old_cost).abs() < tolerance(old_cost),
                "case {case}: {entity:?} dosed ({chord}, {cost}) against ({old_chord}, {old_cost})"
            );
        }
        // The line's doses and the reached exits' fields spend the energy the round lost once,
        // all of it on a rest: each an f32 of its f64 share, so they sum to it within a few f32
        // roundings.
        let dealt: f64 = new
            .deposits
            .iter()
            .map(|line| &line.dose)
            .map(|dose| dose.amount as f64)
            .sum();
        let carried: f64 = new.spall.iter().map(|cone| cone.emitted as f64).sum();
        let lost = 0.5 * body.mass as f64 * (state.speed.powi(2) - new.state.speed.powi(2));
        assert!(
            (dealt + carried - lost).abs() <= 1.0e-6 * lost + 1.0e-3,
            "case {case}: the doses deal {dealt} J and the fields carry {carried} J of the {lost} J \
             lost"
        );
    }
    assert_eq!(
        compared + ricochets + knife_edges,
        400,
        "every case is compared or in a named class"
    );
    assert!(
        knife_edges <= 2,
        "{knife_edges} knife edges: the band is a rounding bound, never a population"
    );
    assert!(compared > 200, "only {compared} cases were compared");
    assert!(
        embeds > 20 && compared - embeds > 20,
        "both verdicts must be exercised: {embeds} rests of {compared}"
    );
}

/// One encounter over `[start, end)` on a one-sample disc, every listed volume present over all
/// of it.
fn stretch(start: f64, end: f64, interface: bool, present: &[(u32, f32)]) -> Encounter {
    Encounter {
        start,
        end,
        interface,
        samples: vec![SampleLayer {
            sample: 0,
            present: present
                .iter()
                .map(|(index, factor)| VolumeContact {
                    volume: volume(*index),
                    material: VolumeMaterial::fixture(*factor),
                    start,
                    end,
                })
                .collect(),
        }],
        disc: 1,
    }
}

/// A SEAM INSIDE ONE SUBSTANCE IS NOT A BOUNDARY. A crossing whose cost is the round's whole
/// potential to the bit gives the same control and speed whether its steel is one volume, two
/// abutting halves of one substance, or one volume duplicated in the same substance. Fixture data:
/// an 88-class body at 450 m/s against reference steel; the length is the one whose drop equals
/// that potential exactly (DERIVED by scalar emulation of the force law's arithmetic).
#[test]
fn a_same_substance_seam_does_not_change_the_outcome() {
    let length = 0.041457119507477665;
    let body = super::super::RoundBody {
        mass: 10.2,
        caliber: 0.088,
        nose_factor: 0.5,
    };
    let round = SolidShot::bind(body, SubstanceRegistry::shipped_static());
    let state = round.at(450.0);
    let steel = REFERENCE_FACTOR;
    let outcome = |encounters: &[Encounter]| {
        let advanced = advance_through(&round, state, encounters, &Limits { rest: 0.0 });
        let chords: Vec<f64> = advanced.doses.values().map(|line| line.chord).collect();
        (advanced.stop, advanced.state.speed, chords)
    };
    let unsplit = outcome(&[stretch(0.0, length, true, &[(1, steel)])]);
    assert_eq!(
        unsplit,
        (None, 0.0, vec![length]),
        "the witness spends the potential exactly"
    );
    let half = 0.5 * length;
    let split = outcome(&[
        stretch(0.0, half, true, &[(1, steel)]),
        stretch(half, length, false, &[(2, steel)]),
    ]);
    let duplicated = outcome(&[stretch(0.0, length, true, &[(1, steel), (2, steel)])]);
    assert_eq!(
        split,
        (None, 0.0, vec![half, length - half]),
        "split in equal halves: each half doses its own volume"
    );
    assert_eq!(
        duplicated,
        (None, 0.0, vec![length, length]),
        "duplicated in the same substance: both copies are dosed, neither owns the chord"
    );
}

/// The game's damage model gives each touching hard pool the energy lost at its own depths.
/// The walk joins same-substance encounters to keep force-law outcomes seam independent; pooling
/// energy across that seam would give equal layers equal dose despite the falling speed. The HP
/// tally and the pen cam rely on the addressed doses. All dimensions, speeds and limits are fixture
/// data; the second case stops in the rear pool with a positive readout remainder.
#[test]
fn touching_pools_receive_the_energy_lost_at_their_own_depths() {
    let body = super::super::RoundBody {
        mass: 10.2,
        caliber: 0.088,
        nose_factor: 0.5,
    };
    let round = SolidShot::bind(body, SubstanceRegistry::shipped_static());
    for (speed, rear_length, rest) in [(800.0, 0.02, 0.0), (450.0, 0.08, 5.0)] {
        let state = round.at(speed);
        let limits = Limits { rest };
        let seam = 0.02;
        let end = seam + rear_length;
        let front = stretch(0.0, seam, true, &[(1, REFERENCE_FACTOR)]);
        let rear = stretch(seam, end, false, &[(2, REFERENCE_FACTOR)]);
        let first = round.advance(state, &front, &limits);
        assert_eq!(first.control, Control::Continue);
        let second = round.advance(first.state, &rear, &limits);
        let joined = advance_through(&round, state, &[front, rear], &limits);
        let whole = round.advance(
            state,
            &stretch(0.0, end, true, &[(1, REFERENCE_FACTOR)]),
            &limits,
        );
        assert_eq!(
            joined.state, whole.state,
            "the seam cannot change the advance"
        );
        let front_energy =
            0.5 * body.mass as f64 * (state.speed.powi(2) - first.state.speed.powi(2));
        let rear_energy = 0.5
            * body.mass as f64
            * (first.state.speed.powi(2)
                - if second.control == Control::Stop {
                    0.0
                } else {
                    second.state.speed.powi(2)
                });
        for (index, expected) in [(1, front_energy), (2, rear_energy)] {
            let actual = lost_at(&joined, volume(index));
            assert!(
                (actual / expected - 1.0).abs() < 1.0e-10,
                "{speed} m/s, pool {index}: {actual} J against its own {expected} J"
            );
        }
        let front_speed_loss = state.speed - first.state.speed;
        let rear_speed_loss = first.state.speed
            - if second.control == Control::Stop {
                0.0
            } else {
                second.state.speed
            };
        for (index, expected) in [(1, front_speed_loss), (2, rear_speed_loss)] {
            assert!(
                (joined.doses[&volume(index)].speed_loss / expected - 1.0).abs() < 1.0e-10,
                "each pool's physical exchange reads its own depths, independently of retained HP energy"
            );
        }
        if rest > 0.0 {
            assert!(joined.stop.is_some());
            assert!(
                joined.state.speed > 0.0,
                "the fixture leaves a readout remainder"
            );
            let total: f64 = joined
                .doses
                .keys()
                .map(|address| lost_at(&joined, *address))
                .sum();
            assert!(
                (total / (0.5 * body.mass as f64 * state.speed.powi(2)) - 1.0).abs() < 1.0e-12,
                "the stopped round's remainder belongs to the rear pool exactly once"
            );
        }
    }
}

/// The game's damage model shares energy only among hard pools present at the same depth. A
/// second pool overlapping the front half of a slab takes half that half's energy, while the
/// slab keeps the rear half's whole dose. A whole-encounter cost split sends rear energy into the
/// already-left pool; the HP tally and pen cam would both misattribute it. All inputs are fixture
/// data, and the unchanged force-law advance supplies the energy at the overlap's boundary.
#[test]
fn partial_overlaps_share_only_the_energy_lost_while_both_are_present() {
    let body = super::super::RoundBody {
        mass: 10.2,
        caliber: 0.088,
        nose_factor: 0.5,
    };
    let round = SolidShot::bind(body, SubstanceRegistry::shipped_static());
    let state = round.at(800.0);
    let limits = Limits { rest: 0.0 };
    let first = round.advance(
        state,
        &stretch(0.0, 0.02, true, &[(1, REFERENCE_FACTOR)]),
        &limits,
    );
    let joined = advance_through(
        &round,
        state,
        &[
            stretch(
                0.0,
                0.02,
                true,
                &[(1, REFERENCE_FACTOR), (2, REFERENCE_FACTOR)],
            ),
            stretch(0.02, 0.04, false, &[(1, REFERENCE_FACTOR)]),
        ],
        &limits,
    );
    let front = 0.5 * body.mass as f64 * (state.speed.powi(2) - first.state.speed.powi(2));
    let rear = 0.5 * body.mass as f64 * (first.state.speed.powi(2) - joined.state.speed.powi(2));
    for (index, expected) in [(1, 0.5 * front + rear), (2, 0.5 * front)] {
        let actual = lost_at(&joined, volume(index));
        assert!(
            (actual / expected - 1.0).abs() < 1.0e-10,
            "pool {index}: {actual} J against its own {expected} J"
        );
    }
}

/// THE STRONGEST-ONLY DOSE AT DEPTH (§13.2's damage law). A pool half inside a plate is dosed only
/// over its open half: the plate takes the energy the round lost wherever the plate is present,
/// the overlap included, and the pool the energy lost behind the plate's back face, its chord the
/// open half alone. A share of the overlap sent into the pool would dose a component clipped into
/// armour through steel the round had not yet got past; the HP tally and pen cam read these doses
/// and chords. Fixture data: an 88-class body, a 0.02 m reference plate, a pool of a tenth of its
/// factor over 0.01–0.03 m.
#[test]
fn a_pool_half_inside_a_plate_is_dosed_only_over_its_open_half() {
    let body = super::super::RoundBody {
        mass: 10.2,
        caliber: 0.088,
        nose_factor: 0.5,
    };
    let round = SolidShot::bind(body, SubstanceRegistry::shipped_static());
    let state = round.at(800.0);
    let limits = Limits { rest: 0.0 };
    let (plate, pool) = (REFERENCE_FACTOR, 0.1 * REFERENCE_FACTOR);
    let through_plate = round.advance(state, &stretch(0.0, 0.02, true, &[(1, plate)]), &limits);
    let joined = advance_through(
        &round,
        state,
        &[
            stretch(0.0, 0.01, true, &[(1, plate)]),
            stretch(0.01, 0.02, true, &[(1, plate), (2, pool)]),
            stretch(0.02, 0.03, true, &[(2, pool)]),
        ],
        &limits,
    );
    assert!(joined.stop.is_none(), "the fixture round perforates");
    let energy = |from: f64, to: f64| 0.5 * body.mass as f64 * (from.powi(2) - to.powi(2));
    let behind = through_plate.state.speed;
    for (index, chord, expected) in [
        (1, 0.02, energy(state.speed, behind)),
        (2, 0.01, energy(behind, joined.state.speed)),
    ] {
        let line = &joined.doses[&volume(index)];
        assert!(
            (line.chord - chord).abs() < 1.0e-12,
            "volume {index}: chord {} against {chord}",
            line.chord
        );
        assert!(
            (lost_at(&joined, volume(index)) / expected - 1.0).abs() < 1.0e-9,
            "volume {index}: {} J against {expected} J",
            lost_at(&joined, volume(index))
        );
    }
}

/// SEQUENTIAL LAYERS ARE ORDERED, NEVER REDUCED. Two plates of different substances in sequence
/// cost the round both of them, never the more resistant one alone. The rigid force law's
/// potential drop is additive over encounters, so a round that perforates both leaves at the same
/// speed in either order (to the rounding of the per-encounter speed round trip); a round that
/// stops inside them stops at a different depth, in a different volume, by order. Fixture data:
/// an 88-class body, 0.05 m of reference steel and 0.05 m of a substance at a tenth of it.
#[test]
fn sequential_layers_advance_in_order_and_cost_both() {
    let body = super::super::RoundBody {
        mass: 10.2,
        caliber: 0.088,
        nose_factor: 0.5,
    };
    let round = SolidShot::bind(body, SubstanceRegistry::shipped_static());
    let (hard, soft) = (REFERENCE_FACTOR, 0.1 * REFERENCE_FACTOR);
    let through = |speed: f32, layers: [(u32, f32); 2]| {
        let encounters: Vec<Encounter> = layers
            .iter()
            .enumerate()
            .map(|(index, layer)| {
                let start = 0.05 * index as f64;
                stretch(start, start + 0.05, true, &[*layer])
            })
            .collect();
        advance_through(&round, round.at(speed), &encounters, &Limits { rest: 0.0 })
    };
    let hard_alone = advance_through(
        &round,
        round.at(1000.0),
        &[stretch(0.0, 0.05, true, &[(1, hard)])],
        &Limits { rest: 0.0 },
    );

    let hard_first = through(1000.0, [(1, hard), (2, soft)]);
    let soft_first = through(1000.0, [(2, soft), (1, hard)]);
    assert_eq!((hard_first.stop, soft_first.stop), (None, None));
    assert!(
        hard_first.state.speed < hard_alone.state.speed,
        "the soft plate behind the hard one costs the round: {} against {}",
        hard_first.state.speed,
        hard_alone.state.speed
    );
    assert!(
        (hard_first.state.speed / soft_first.state.speed - 1.0).abs() < 1.0e-12,
        "{} against {}",
        hard_first.state.speed,
        soft_first.state.speed
    );

    let hard_first = through(200.0, [(1, hard), (2, soft)]);
    let soft_first = through(200.0, [(2, soft), (1, hard)]);
    let (Some(a), Some(b)) = (hard_first.stop, soft_first.stop) else {
        panic!("both orders stop the round inside the stack");
    };
    assert!(
        a < 0.05 && b > 0.05,
        "hard first rests at {a}, soft first at {b}"
    );
    assert!(!hard_first.doses.contains_key(&volume(2)));
    assert!(soft_first.doses.contains_key(&volume(1)));
}

/// Every sample hands off on the span its own entrance walk covered, `t ∈ [0, length]`.
///
/// A seed is the walk's presence at the hand-off `t`, and outside the walked span there is none to
/// read: behind the start lies ground the ray swept before this corridor, past the end ground no
/// corridor has walked. A seed read there is a guess, and the transit resumed on it panics on
/// material the sample sits in (`UnexpectedExit`). The samples that never touch the surface hand
/// off at the crossing's depth, clamped to the span: here a plate tilted 50° whose edge runs along
/// the axis, met by half the disc just past the start and just short of the end, so a plane through
/// it, extrapolated across the other half, would cross that half behind the start and past the end.
///
/// FIXTURE DATA: the tilt, depths and chords; a thin plate near the end so its exit closes inside
/// the corridor.
#[test]
fn every_hand_off_lies_on_the_span_its_sample_walked() {
    let laws = WalkLaws::default();
    let tilt = 50f32.to_radians();
    let normal = Vec3::new(0.0, tilt.sin(), -tilt.cos());
    let frame = DiscFrame::from_axis_and_reference(AXIS, Vec3::Y).unwrap();
    let offsets = disc_offsets(&frame, 0.044, DEFAULT_RING);
    let length = 2.0;
    // (front face on the axis, chord, which side of the disc meets the plate)
    for (front, chord, met_above) in [(0.02, 0.1, true), (1.98, 0.005, false)] {
        let corridor = disc_along(
            Vec3::ZERO,
            AXIS,
            frame,
            0.044,
            length,
            &[Slab::at(1, 0, front, normal, chord)],
            |index| (offsets[index].y >= 0.0) == met_above || offsets[index].y == 0.0,
        );
        let walked = walk_disc(&corridor, &table(&[(1, 1000.0)]), &laws).unwrap();
        let Begin::Transit(request) = begin(&walked, &AP_88, &laws).unwrap() else {
            panic!("front {front}: the plate is entered")
        };
        for (sample, RayCut { at, .. }) in request.cuts.iter().enumerate() {
            assert!(
                (0.0..=f64::from(length)).contains(at),
                "front {front}: sample {sample} hands off at {at} on [0, {length}]"
            );
        }
    }
}

/// Two pieces the disc meets at overlapping depths: a plate grazed at 75° by the disc's upper part,
/// and a block the rest of the disc meets inside the plate's depth.
#[derive(Clone, Copy)]
struct Straddle {
    plate: Slab,
    block: Slab,
    /// The block's part behind the plate, which only the plate's samples meet.
    behind: Option<Slab>,
}

impl Straddle {
    const FRAME: DiscFrame = DiscFrame {
        u: Vec3::X,
        v: Vec3::Y,
    };

    /// The block's front at `block` m along the axis. FIXTURE DATA: the plate is 25 mm thick at 75°
    /// (97 mm of chord, 25 mm steel-equivalent, so the fixture contact bites) and crosses the
    /// axis at 0.5 m; the block is 80 mm thick and square to the axis.
    fn at(block: f32) -> Self {
        let incidence = 75f32.to_radians();
        Self {
            plate: Slab::at(
                1,
                0,
                0.5,
                Vec3::new(0.0, -incidence.sin(), -incidence.cos()),
                0.025 / incidence.cos(),
            ),
            block: Slab::at(2, 1, block, -AXIS, 0.08),
            behind: None,
        }
    }

    /// The block 300 mm deep from its front at `block` m, stepped back to 0.55 m above the plate's
    /// samples: one piece, its two parts sharing a primitive and overlapping along the axis, so one
    /// crossing event. With `behind`, the plate's samples meet that stepped part, 35 mm past the
    /// plate's last exit at 0.515 m (DERIVED). FIXTURE DATA.
    fn deep(block: f32, behind: bool) -> Self {
        Self {
            block: Slab::at(2, 1, block, -AXIS, 0.30),
            behind: behind.then(|| Slab::at(2, 1, 0.55, -AXIS, block + 0.30 - 0.55)),
            ..Self::at(block)
        }
    }

    /// The pieces sample `index` meets: the plate, and the block's part behind it, above
    /// `y = 20 mm` across the disc (five ring samples); the block's front below.
    fn pieces(&self, offsets: &[Vec3], index: usize) -> Vec<Slab> {
        if offsets[index].y > 0.02 {
            [Some(self.plate), self.behind]
                .into_iter()
                .flatten()
                .collect()
        } else {
            vec![self.block]
        }
    }

    fn entrance(&self, offsets: &[Vec3], length: f32) -> DiscCorridor {
        DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length,
            radius: 0.044,
            frame: Self::FRAME,
            samples: offsets
                .iter()
                .enumerate()
                .map(|(index, offset)| {
                    sample(
                        *offset,
                        self.pieces(offsets, index)
                            .iter()
                            .flat_map(|piece| piece.hits(*offset, AXIS, length, false))
                            .collect(),
                    )
                })
                .collect(),
        }
    }

    fn transit(&self, offsets: &[Vec3], request: &TransitRequest) -> DiscCorridor {
        request.cut(self.entrance(offsets, request.reach(2.0)), 2.0)
    }
}

/// A disc that meets two separate pieces at overlapping depths reads both, whichever it meets
/// first, resolves, and charges both.
///
/// A piece joins the crossing when it begins before the crossing so far ends. The plate's faces lie
/// 0.336–0.418 m along the axis, its mean entry at 0.377 m, and its crossing ends at 0.515 m
/// (DERIVED from the fixture), so the block joins with its front ahead of the plate's earliest face
/// (0.33 m: the block is struck first), between that face and the plate's mean entry (0.35 m), or
/// past it (0.43 m). Every sample hands off on its own face, so the read covers the whole disc and
/// presents the same surface in each case. A join decided by the first piece's mean entry instead
/// read the block alone at 0.33 m, its plate samples read without the plate, and at 0.43 m read the plate
/// alone.
#[test]
fn a_disc_meeting_two_pieces_at_overlapping_depths_resolves() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let offsets = disc_offsets(&Straddle::FRAME, 0.044, DEFAULT_RING);
    let mut reads = Vec::new();
    for block in [0.33, 0.35, 0.43] {
        let straddle = Straddle::at(block);
        let walked = walk_disc(&straddle.entrance(&offsets, 2.0), &volumes, &laws).unwrap();
        assert_eq!(
            walked.events.len(),
            2,
            "block {block}: two pieces, two events"
        );
        let request = transit_request(&walked, &AP_88, &laws);
        assert_eq!(
            request.entrance.coverage, 1.0,
            "block {block}: the entrance reads both pieces"
        );
        for (sample, cut) in request.cuts.iter().enumerate() {
            assert_eq!(
                cut.at, walked.walks[sample].runs[0].start,
                "block {block}: sample {sample} hands off on its own face"
            );
        }

        let transit = walk_disc(&straddle.transit(&offsets, &request), &volumes, &laws).unwrap();
        let plan = finish_at(&transit, &request, AP_88_CAPABILITY)
            .unwrap_or_else(|error| panic!("block {block}: {error:?}"));
        for piece in [1, 2] {
            assert!(
                plan.deposits
                    .iter()
                    .map(|line| &line.dose)
                    .any(|dose| dose.address == volume(piece) && dose.amount > 0.0),
                "block {block}: piece {piece} is charged: {:?}",
                plan.deposits
            );
        }
        reads.push((block, request.entrance));
    }
    let (_, first) = &reads[0];
    for (block, read) in &reads[1..] {
        assert_eq!(read.normal, first.normal, "block {block}: same surface");
        assert!(
            (read.resistance_charge / first.resistance_charge - 1.0).abs() < 1.0e-6,
            "block {block}: equivalent thickness within the collected f32 rounding"
        );
        assert!(
            (read.steel_equivalent - first.steel_equivalent).abs()
                <= 1.0e-6 * first.steel_equivalent,
            "block {block}: {} steel-equivalent against {}",
            read.steel_equivalent,
            first.steel_equivalent
        );
    }
}

/// The entrance reads the face each sample hands off on, never material behind it on that
/// sample's ray.
///
/// [`Straddle::deep`]: the plate's samples also meet the block's stepped part behind the plate. The
/// block joins the crossing, and that part is in the block's event, so a read over every run of
/// the block would add the block behind to the plate those samples strike: spaced armour read as
/// one plate, its thin-plate contact changed. The read with the block behind is the read without it, whichever
/// piece is struck first, and the transit still charges the block behind.
#[test]
fn the_entrance_reads_no_material_behind_a_face() {
    let laws = WalkLaws::default();
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let offsets = disc_offsets(&Straddle::FRAME, 0.044, DEFAULT_RING);
    for block in [0.33, 0.35] {
        let read = |straddle: Straddle| {
            let walked = walk_disc(&straddle.entrance(&offsets, 2.0), &volumes, &laws).unwrap();
            assert_eq!(walked.events.len(), 2, "block {block}: two pieces");
            let request = transit_request(&walked, &AP_88, &laws);
            let transit =
                walk_disc(&straddle.transit(&offsets, &request), &volumes, &laws).unwrap();
            let plan = finish_at(&transit, &request, AP_88_CAPABILITY)
                .unwrap_or_else(|error| panic!("block {block}: {error:?}"));
            (request.entrance, plan)
        };
        let (bare, _) = read(Straddle::deep(block, false));
        let (behind, plan) = read(Straddle::deep(block, true));
        assert_eq!(behind, bare, "block {block}: the block behind is read");
        assert!(
            plan.crossing
                .encounters
                .iter()
                .any(
                    |encounter| encounter.samples.iter().any(|layer| offsets[layer.sample].y
                        > 0.02
                        && layer
                            .present
                            .iter()
                            .any(|contact| contact.volume == volume(2)))
                ),
            "block {block}: the transit's crossing holds the block behind the plate"
        );
    }
}

/// The hand-off fixture of [`a_crossing_resolves_the_same_however_far_its_entrance_was_walked`]: a
/// plate tilted 60° whose edge runs along the axis, its front crossing the axis at 1 m, met by the
/// lower half of the disc and the two samples on its edge; behind it a plate oblique to every axis
/// here, which every sample meets.
struct EdgeAndBehind {
    edge: Slab,
    behind: Slab,
    offsets: Vec<Vec3>,
}

impl EdgeAndBehind {
    const FRAME: DiscFrame = DiscFrame {
        u: Vec3::X,
        v: Vec3::Y,
    };

    fn new() -> Self {
        let tilt = 60f32.to_radians();
        Self {
            edge: Slab::at(1, 0, 1.0, Vec3::new(0.0, tilt.sin(), -tilt.cos()), 0.005),
            behind: Slab::at(2, 1, 1.4, Vec3::new(0.4, 0.3, -1.0), 0.05),
            offsets: disc_offsets(&Self::FRAME, 0.044, DEFAULT_RING),
        }
    }

    fn entrance(&self, length: f32) -> DiscCorridor {
        DiscCorridor {
            anchor: Vec3::ZERO,
            origin: Vec3::ZERO,
            axis: AXIS,
            length,
            radius: 0.044,
            frame: Self::FRAME,
            samples: self
                .offsets
                .iter()
                .map(|offset| {
                    // The edged plate only below its edge.
                    let edge = (offset.y <= 0.0).then_some(self.edge);
                    let met = edge.into_iter().chain([self.behind]);
                    sample(
                        *offset,
                        met.flat_map(|slab| slab.hits(*offset, AXIS, length, false))
                            .collect(),
                    )
                })
                .collect(),
        }
    }
}

/// A crossing, and the one behind it, resolve the same however far the entrance was walked, once
/// that walk closes.
///
/// A sample the edged plate never touches hands off at the crossing's own depth. Changing that
/// start with the query reach can omit material before the later start; the plate behind must
/// retain the same cost, dose and spall under every sufficient discovery reach.
///
/// FIXTURE DATA: [`EdgeAndBehind`]. The edged plate's crossing ends 55 mm short of the 1.06 m walk
/// (closed, with the weld lookahead to spare), and the two samples farthest above its edge cross
/// its plane past that walk's end (DERIVED: 1 m + r·sin θ·tan 60° for their ring angle θ).
#[test]
fn a_crossing_resolves_the_same_however_far_its_entrance_was_walked() {
    let laws = WalkLaws::default();
    let fixture = EdgeAndBehind::new();
    let volumes = table(&[(1, 1000.0), (2, 1000.0)]);
    let resolve = |length: f32| {
        let walked = walk_disc(&fixture.entrance(length), &volumes, &laws).unwrap();
        let request = transit_request(&walked, &AP_88, &laws);
        let transit = request.cut(fixture.entrance(request.reach(2.0)), 2.0);
        let transit = walk_disc(&transit, &volumes, &laws).unwrap();
        let first = finish_at(&transit, &request, AP_88_CAPABILITY).unwrap();
        let Outcome::Perforated { t, .. } = first.outcome else {
            panic!("the {length} m walk: the edged plate is perforated")
        };
        let resume = t + super::super::MARCH_EPS;
        let starts: Vec<SampleSeed> = transit
            .walks
            .iter()
            .enumerate()
            .map(|(sample, walk)| SampleSeed {
                sample,
                offset: transit.offsets[sample],
                t: f64::from(resume),
                inside: walk.inside_at(f64::from(resume), &laws),
            })
            .collect();
        let onward =
            |length: f32| resumed_disc(&transit, resume, &starts, length, &[fixture.behind]);
        let next = walk_disc(&onward(2.0), &volumes, &laws).unwrap();
        let next_request = transit_request(&next, &AP_88, &laws);
        let next_transit = next_request.cut(onward(next_request.reach(2.0)), 2.0);
        let next_transit = walk_disc(&next_transit, &volumes, &laws).unwrap();
        let behind = finish_at(&next_transit, &next_request, AP_88_CAPABILITY).unwrap();
        (request, first, behind)
    };

    let (short_request, short_first, short_behind) = resolve(1.06);
    let (long_request, long_first, long_behind) = resolve(3.0);
    assert_eq!(short_request, long_request, "the hand-off is the same");
    assert_eq!(short_first, long_first, "the edged plate resolves the same");
    assert_eq!(
        short_behind, long_behind,
        "the plate behind resolves the same"
    );
}

/// The game's damage model may refuse an invalid spawn basis, but must never replace a broken
/// transported frame with another roll. The round's sampling continuity relies on that distinction.
#[test]
fn invalid_sampling_frames_are_refused_without_reanchoring() {
    for axis in [Vec3::ZERO, Vec3::NAN] {
        assert!(DiscFrame::anchored(axis).is_none());
    }
    assert!(DiscFrame::from_axis_and_reference(Vec3::Z, Vec3::NAN).is_none());
    let frame = DiscFrame::anchored(Vec3::Z).unwrap();
    let reversed = frame.transport(Vec3::Z, Vec3::NEG_Z);
    assert!(reversed.u.dot(Vec3::NEG_Z).abs() < 1.0e-5);
    assert!(reversed.u.cross(reversed.v).dot(Vec3::NEG_Z) > 0.99);
    assert!(std::panic::catch_unwind(|| frame.transport(Vec3::Z, Vec3::ZERO)).is_err());
    let collapsed = DiscFrame {
        u: Vec3::Z,
        v: Vec3::X,
    };
    assert!(std::panic::catch_unwind(|| collapsed.transport(Vec3::Z, Vec3::Z)).is_err());
}

// The game's damage model: independent per-volume work read from the force-law stretches before
// any exit partitions it. The depth-attribution tests below the walk rely on this budget.
fn lost_at<S>(advanced: &Advanced<S>, address: Entity) -> f64 {
    advanced
        .stretches
        .iter()
        .flat_map(|stretch| &stretch.lines)
        .filter(|(volume, _, _)| *volume == address)
        .map(|(_, _, energy)| energy)
        .sum()
}

/// The game's damage model: the contact law's class proofs. Fixture lengths and speeds sweep
/// construction scales; each preset and the reference facts are read from their data owners.
#[test]
fn pressure_contact_obeys_its_class_invariants_and_closed_form() {
    let laws = WalkLaws::default();
    let reference = laws.reference.cavity_strength();
    let shear = laws.reference.flow_strength / 3.0_f64.sqrt();
    let saturation = reference / (4.0 * shear);
    println!("DERIVED contact saturation: {saturation:.6} calibres");
    let registry = crate::rounds::RoundRegistry::shipped();
    for (class, contact) in registry.contact_presets() {
        for speed in [0.0, 1.0, 400.0, 1000.0] {
            let shot = Shot {
                caliber: 0.05,
                speed,
                contact,
            };
            for thickness in [0.0, 1.0e-6, 0.05, 10.0] {
                assert!(
                    !skids(&shot, 1.0, thickness, 1.0, &laws),
                    "head-on never skids"
                );
            }
        }
        for speed in [100.0, 500.0, 1000.0] {
            for caliber in [0.008, 0.05, 0.1] {
                let shot = Shot {
                    caliber,
                    speed,
                    contact,
                };
                for factor in [0.05, 0.5, 1.0, 2.0] {
                    for ratio in [0.01, 0.5, 1.0, 2.0, 5.0] {
                        let thickness = caliber * ratio;
                        let ratio = f64::from(thickness) / f64::from(caliber);
                        let resistance = (f64::from(factor) * reference)
                            .min(4.0 * shear * ratio * (ratio / saturation).sqrt());
                        let x = resistance
                            / (2.0 * f64::from(contact.density) * f64::from(speed).powi(2));
                        let critical_sine = (1.0 + x * x).sqrt() - x;
                        for degrees in 0..180 {
                            let angle = (degrees as f32 * 0.5).to_radians();
                            let expected = f64::from(angle.sin()) > critical_sine;
                            assert_eq!(
                                skids(&shot, angle.cos(), thickness, factor, &laws),
                                expected,
                                "{class} {speed} {caliber} {factor} {ratio} {degrees}"
                            );
                            // Replica scaling: lengths × k and mass × k³ leave pressure contact unchanged.
                            for k in [0.25, 4.0] {
                                let scaled = Shot {
                                    caliber: caliber * k,
                                    ..shot
                                };
                                assert_eq!(
                                    skids(&scaled, angle.cos(), thickness * k, factor, &laws),
                                    expected
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    // Mutants: a fixed threshold, the strength sign reversed, or an uncapped thickness term.
    let base = AP_88;
    let limit = |shot: Shot, thickness: f32, factor: f32| {
        let (mut low, mut high) = (0.0_f32, std::f32::consts::FRAC_PI_2);
        for _ in 0..30 {
            let mid = (low + high) * 0.5;
            if skids(&shot, mid.cos(), thickness, factor, &laws) {
                high = mid;
            } else {
                low = mid;
            }
        }
        low
    };
    let thickness = base.caliber * saturation as f32 * 4.0;
    let mut denser = base;
    denser.contact.density *= 2.0;
    assert!(limit(denser, thickness, 1.0) > limit(base, thickness, 1.0));
    assert!(
        limit(
            Shot {
                speed: base.speed * 2.0,
                ..base
            },
            thickness,
            1.0
        ) > limit(base, thickness, 1.0)
    );
    assert!(limit(base, thickness, 2.0) < limit(base, thickness, 1.0));
    let saturated = base.caliber * saturation as f32;
    assert_eq!(
        limit(base, saturated * 2.0, 1.0),
        limit(base, saturated * 8.0, 1.0)
    );
    let mut previous = limit(base, 0.0, 1.0);
    for step in 1..=100 {
        let current = limit(base, saturated * step as f32 / 100.0, 1.0);
        assert!(
            current < previous,
            "thicker plates lower the skid limit up to saturation"
        );
        previous = current;
    }
    assert!(limit(base, 1.0e-8, 1.0).to_degrees() > 89.9);
}

/// The game's damage model: thin-plate capacity joins bulk resistance continuously at its
/// derived knee. Mutants: plain plug shear, a discontinuous knee or a thickness sign reversal;
/// plate authors rely on thinner plates never lowering the skid limit.
#[test]
fn plate_capacity_rises_continuously_to_bulk_and_below_plain_plug_shear() {
    let laws = WalkLaws::default();
    let reference = laws.reference.cavity_strength();
    let shear = laws.reference.flow_strength / 3.0_f64.sqrt();
    let saturation = reference / (4.0 * shear);
    let at = |fraction| contact_resistance(saturation * fraction, 1.0, &laws);
    let mut previous = at(0.0);
    for step in 1..=1000 {
        let fraction = f64::from(step) / 1000.0; // Fixture sampling of the whole thin branch.
        let actual = at(fraction);
        assert!(actual > previous);
        if step < 1000 {
            assert!(actual < 4.0 * shear * saturation * fraction);
        }
        previous = actual;
    }
    assert!((at(1.0) / reference - 1.0).abs() < 1.0e-12);
    // Fixture neighbourhood: a jump at the knee exceeds the continuity bound.
    for offset in [1.0e-3, 1.0e-6, 1.0e-9] {
        assert!(at(1.0 - offset) < at(1.0));
        assert!((at(1.0 - offset) / reference - 1.0).abs() < 2.0 * offset);
        assert_eq!(at(1.0 + offset), at(2.0));
    }
}

/// The game's damage model: a harder backing cannot replace the entrance's soft slope share.
/// Mutant: read the crossing's strongest factor; soft-faced construction relies on this seam.
#[test]
fn the_slope_share_reads_the_entrance_not_the_backing() {
    let laws = WalkLaws::default();
    let normal = Vec3::new(0.0, 1.0, -1.0).normalize();
    let facing = Slab::at(1, 0, 0.5, normal, 0.02); // Fixture geometry and factors.
    let backing = Slab::at(2, 0, 0.52, normal, 0.02);
    let shot = Shot {
        contact: crate::rounds::ContactPreset::fixture(),
        ..AP_88
    };
    for factor in [40.0, 150.0, 800.0] {
        let read = |slabs: &[Slab]| {
            let walked = walk_disc(
                &entrance_disc(slabs, 2.0),
                &table(&[(1, factor), (2, laws.rha_reference)]),
                &laws,
            )
            .unwrap();
            let event = walked.hand_off().unwrap().unwrap().read;
            let capacity = super::super::physical_laws::PhysicalLaws::shipped()
                .plate_capacity
                .charge(event.normal_thickness(walked.axis) / f64::from(shot.caliber));
            transit_request(&walked, &shot, &laws)
                .entrance
                .resistance_charge
                / capacity
        };
        assert!((read(&[facing]) / read(&[facing, backing]) - 1.0).abs() < 1.0e-6);
        assert!(read(&[facing]) > 1.0);
        let steel = walk_disc(
            &entrance_disc(&[facing], 2.0),
            &table(&[(1, laws.rha_reference)]),
            &laws,
        )
        .unwrap();
        let event = steel.hand_off().unwrap().unwrap().read;
        let capacity = super::super::physical_laws::PhysicalLaws::shipped()
            .plate_capacity
            .charge(event.normal_thickness(steel.axis) / f64::from(shot.caliber));
        assert!(
            read(&[facing])
                < transit_request(&steel, &shot, &laws)
                    .entrance
                    .resistance_charge
                    / capacity
        );
    }
}

/// The game's damage model reads the union's strongest cofacial material, independently of keys.
/// Mutant: the mark owner's softer factor changes skid or slope while resistance stays steel.
#[test]
fn cofacial_material_reads_do_not_depend_on_volume_keys() {
    let laws = WalkLaws::default();
    let shot = Shot {
        contact: crate::rounds::ContactPreset::fixture(),
        ..AP_88
    };
    for angle in [30.0_f32, 76.0] {
        let normal = Vec3::new(0.0, angle.to_radians().sin(), -angle.to_radians().cos());
        let slabs = [
            Slab::at(1, 0, 0.5, normal, 0.4),
            Slab::at(2, 1, 0.5, normal, 0.4),
        ];
        let reference = walk_disc(
            &entrance_disc(&slabs[1..], 2.0),
            &table(&[(2, 1000.0)]),
            &laws,
        )
        .unwrap();
        let expected = begin(&reference, &shot, &laws).unwrap();
        for factors in [[(1, 10.0), (2, 1000.0)], [(1, 1000.0), (2, 10.0)]] {
            let walked = walk_disc(&entrance_disc(&slabs, 2.0), &table(&factors), &laws).unwrap();
            assert_eq!(walked.events[0].entrance_factor, 1000.0);
            let actual = begin(&walked, &shot, &laws).unwrap();
            assert_eq!(
                std::mem::discriminant(&actual),
                std::mem::discriminant(&expected)
            );
            let read = |begin: &Begin| match begin {
                Begin::Transit(request) => request.entrance,
                Begin::Ricochet { entrance, .. } | Begin::Held { entrance, .. } => *entrance,
                Begin::Miss => panic!("the fixture face is occupied"),
            };
            assert_eq!(
                read(&actual).resistance_charge,
                read(&expected).resistance_charge
            );
            assert_eq!(
                read(&actual).steel_equivalent,
                read(&expected).steel_equivalent
            );
        }
    }
}

/// The game's damage model locates a contact already holding the disc at its present samples.
/// Mutant: average in a free sample's future entry, moving a resting strike ahead of its clock.
#[test]
fn a_partly_held_disc_does_not_locate_its_strike_at_a_future_entry() {
    let mut held = sample(Vec3::ZERO, plate(1, 0, -0.5, 1.625));
    held.hits.remove(0);
    held.initial_presence = vec![ShellKey {
        volume: volume(1),
        primitive: prim(0),
        shell: 0,
    }];
    let mut disc = point_disc(2.0, held);
    disc.radius = 0.044;
    disc.samples
        .push(sample(Vec3::NEG_X * 0.04, plate(1, 0, 1.5, 1.75)));
    let walked = walk_disc(&disc, &table(&[(1, 1000.0)]), &WalkLaws::default()).unwrap();
    let event = &walked.events[0];
    assert_eq!(
        event.coverage, 1.0,
        "the present and future samples share one event"
    );
    assert_eq!(event.start, 0.0);
    assert_eq!(event.entry_position.dot(AXIS), 0.0);
    assert!(event.entry_position.length() <= disc.radius);
}

/// The game's damage model: the collected plate capacity must reach the production finish
/// driver; a round between thin and bulk limits perforates only the thin plate. Mutant: leave
/// the old unit charge on the advance. Fixture geometry; the charge reads its authored owner.
#[test]
fn the_thin_plate_work_share_reaches_the_resolved_crossing() {
    let laws = WalkLaws::default();
    let caliber = AP_88.caliber;
    for ratio in [0.05, 0.25, 0.5, 1.0, 2.0] {
        let thickness = caliber * ratio;
        let slabs = [Slab::at(1, 0, 0.5, -AXIS, thickness)];
        let volumes = table(&[(1, laws.rha_reference)]);
        let entrance = walk_disc(&entrance_disc(&slabs, 2.0), &volumes, &laws).unwrap();
        let request = transit_request(&entrance, &AP_88, &laws);
        let transit = walk_disc(&transit_disc(&request, &slabs, 2.0), &volumes, &laws).unwrap();
        let event = &transit.events[0];
        let capacity = super::super::physical_laws::PhysicalLaws::shipped()
            .plate_capacity
            .charge(f64::from(thickness) / f64::from(caliber));
        assert!((request.entrance.resistance_charge - capacity).abs() < 1.0e-6);
        if ratio < 1.0 {
            let budget = event.cost * (1.0 + capacity as f32) * 0.5;
            let plan = finish_at(&transit, &request, budget).unwrap();
            assert!(matches!(plan.outcome, Outcome::Perforated { .. }));
            assert!(plan.state.speed > 0.0 && plan.cost_spent < budget);
        } else {
            assert_eq!(request.entrance.resistance_charge, 1.0);
        }
    }
}

/// The game's damage model: a thick soft body retains the bulk law; material resistance is
/// separate from the geometric plate opening. Mutant: use steel-equivalent thickness for capacity.
/// Fixture dimensions and factors; construction consumers rely on this distinction.
#[test]
fn thick_soft_bodies_do_not_become_thin_plates() {
    let laws = WalkLaws::default();
    let thickness = AP_88.caliber * 2.0;
    let slabs = [Slab::at(1, 0, 0.5, -AXIS, thickness)];
    for factor in [0.1, 10.0, 500.0, 1000.0, 5000.0] {
        let volumes = table(&[(1, factor)]);
        let walked = walk_disc(&entrance_disc(&slabs, 2.0), &volumes, &laws).unwrap();
        assert_eq!(
            transit_request(&walked, &AP_88, &laws)
                .entrance
                .resistance_charge,
            1.0
        );
    }
}

/// The game's damage model: the driver must use the capacity law its caller supplies.
/// A hidden shipped-law lookup ignores these valid fixture fits and breaks that seam.
#[test]
fn the_walk_reads_its_supplied_capacity_law() {
    let slabs = [Slab::at(1, 0, 0.5, -AXIS, AP_88.caliber * 0.25)];
    for shear_slope in [1.0, 2.0] {
        // Fixture fits.
        let laws = WalkLaws {
            plate_capacity: ron::from_str(&format!(
                "(shear_slope: {shear_slope}, opening_share: 0.8, return_power: 1.0)"
            ))
            .unwrap(),
            ..WalkLaws::default()
        };
        laws.plate_capacity.validate("fixture").unwrap();
        let walked = walk_disc(
            &entrance_disc(&slabs, 2.0),
            &table(&[(1, laws.rha_reference)]),
            &laws,
        )
        .unwrap();
        let request = transit_request(&walked, &AP_88, &laws);
        assert!((request.entrance.resistance_charge - shear_slope * 0.25).abs() < 1.0e-6);
    }
}
