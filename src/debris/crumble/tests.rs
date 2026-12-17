//! Crumble invariants in the game's environment destruction model (game
//! state only). Asset-backed fixtures select members by construction properties; inline
//! fixtures state their geometry and material inputs.

use super::*;
use crate::construction::fracture::parts::Designs;
use crate::construction::tests::shipped_house;
use crate::contact_transfer::ContactTransfer;

/// A fixture reading's entity: the moving group, another body, and a chunk's collider at `c + 1`.
fn entity(raw: u32) -> Entity {
    Entity::from_raw_u32(raw).expect("a fixture id")
}

const DT: f32 = crate::sim_tick::SIM_STEP.dt();

const GROUP: u32 = 1_000_000;
const GROUND: u32 = 1_000_001;

fn collider(c: usize) -> Entity {
    entity(u32::try_from(c).unwrap() + 1)
}

/// A released part: the shipped house's breakable element with the most internal joints, every
/// joint leaving it parted (as a release leaves it), and each chunk's lowest point (m).
struct Part {
    structure: Structure,
    state: State,
    group: ChunkGroup,
    low: Vec<f32>,
    designs: Designs,
}

fn released_part() -> Part {
    bevy::tasks::ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
    let breakage = Breakage::new(shipped_house(), 1);
    let structure = Structure::clone(&breakage.live.structure);
    let layout = &breakage.kind.layout;
    let internal = |e: usize, joint: &crate::construction::fracture::Joint| {
        matches!(joint.b, Side::Chunk(b)
            if layout.element_of[joint.a] as usize == e && layout.element_of[b] as usize == e)
    };
    let element = (0..layout.elements.len())
        .max_by_key(|&e| structure.joints.iter().filter(|j| internal(e, j)).count())
        .expect("the house has elements");
    let group = ChunkGroup::new(
        (0..structure.chunks.len())
            .filter(|&c| layout.element_of[c] as usize == element && !structure.buried(c))
            .collect(),
    );
    let mut state = breakage.live.state.clone();
    state.retain_group(&group);
    for (j, joint) in structure.joints.iter().enumerate() {
        if !internal(element, joint) {
            state.separated[j] = true;
        }
    }
    let low = group
        .iter()
        .map(|&c| {
            (structure.block(c, &layout.blocks).points)
                .iter()
                .map(|p| p.y)
                .fold(f32::INFINITY, f32::min)
        })
        .collect();
    Part {
        structure,
        state,
        group,
        low,
        designs: breakage.kind.equilibrium.designs.clone(),
    }
}

impl Part {
    fn mass(&self) -> f32 {
        self.group
            .iter()
            .map(|&c| self.structure.chunks[c].mass)
            .sum()
    }

    /// A flat landing on the ground at `speed` m/s ([`Self::landing_on`]).
    fn landing(&self, speed: f32) -> (Vec<Touch>, f32) {
        self.landing_on(speed, Contactor::ground())
    }

    /// Its lowest course: every chunk (by index into the group) whose lowest point lies within a
    /// millimetre of the part's.
    fn course(&self) -> Vec<usize> {
        let floor = self.low.iter().copied().fold(f32::INFINITY, f32::min);
        (0..self.group.len())
            .filter(|&i| self.low[i] - floor < 1e-3)
            .collect()
    }

    /// A ground contact point on chunk `group[i]` at its lowest point, closing at `speed` m/s with
    /// effective mass `mass` kg, the solver having moved `moved` N·s into the ground through it.
    fn point(&self, i: usize, speed: f32, mass: f32, moved: f32) -> ContactTransfer {
        let c = self.group[i];
        let centroid = self.structure.chunks[c].centroid;
        ContactTransfer {
            reference: entity(GROUP),
            reference_collider: collider(c),
            other: entity(GROUND),
            other_collider: entity(GROUND),
            point: Vec3::new(centroid.x, self.low[i], centroid.z),
            normal: Vec3::NEG_Y,
            impulse: Vec3::NEG_Y * moved,
            effective_mass: mass,
            closing_speed: speed,
            friction: 0.0,
        }
    }

    /// The touches and energy the production adapter ([`landings`], [`touches`]) reads from
    /// `transfers` on the part, as a moving group at rest speed zero, against the ground.
    fn read(&self, transfers: &ContactTransfers) -> (Vec<Touch>, f32) {
        let ids: BTreeMap<Entity, usize> = self.group.iter().map(|&c| (collider(c), c)).collect();
        let landings = landings(transfers, |body| (body == entity(GROUP)).then_some(0.0));
        let landing = &landings[&entity(GROUP)];
        touches(
            &self.structure,
            Transform::IDENTITY,
            landing,
            |collider| ids[&collider],
            |_| Contactor::ground(),
        )
    }

    /// A flat landing on `against` at `speed` m/s, as the solver reads a plastic stop: the part's
    /// momentum `M v` as one blow, shared by its lowest course ([`Self::course`]) at their lowest
    /// points, upward, through the landing's force law ([`landing_force`]). With the kinetic
    /// energy it dissipates, `½ M v²`.
    fn landing_on(&self, speed: f32, against: Contactor) -> (Vec<Touch>, f32) {
        let course = self.course();
        let blow = Vec3::Y * self.mass() * speed / course.len() as f32;
        let touches = course
            .iter()
            .map(|&i| {
                let c = self.group[i];
                let centroid = self.structure.chunks[c].centroid;
                Touch {
                    chunk: c,
                    at: Vec3::new(centroid.x, self.low[i], centroid.z),
                    force: landing_force(&self.structure, c, against, (blow, Vec3::ZERO, speed)),
                }
            })
            .collect();
        (touches, 0.5 * self.mass() * speed * speed)
    }

    fn crumble(&self, touches: &[Touch], energy: f32) -> Crumble {
        crumble(
            &self.structure,
            &self.state,
            &self.designs,
            &self.group,
            touches,
            energy,
        )
    }

    /// The failures of the landing's first field under `touches`, before any energy is judged.
    fn failures(&self, touches: &[Touch]) -> Vec<Failure> {
        Assessment::landing(
            &self.designs,
            &self.structure,
            &mut self.state.clone(),
            &loads(touches),
        )
        .failures
    }

    /// The least speed at which a flat landing on `against` fails a bond by the field verdict
    /// ([`Part::failures`]), m/s: a search on that verdict, so the speed is the verdict's own
    /// onset, not a derivation independent of it. Its step assumes the free part's field linear in
    /// the contact force (uniform gravity cancels): a tension crack starts at the force share
    /// `k = σ_t / σ`, a shear crack, where `τ = c + μ p`, at `k = c / (τ − μ p)`, and the Hertz
    /// peak grows as `(m v²)^(3/5)`, so the speed falls by `k^(5/6)` to the named mode's own speed,
    /// until no bond is over or f32 no longer resolves the step (a mode read at its own speed is
    /// over by rounding alone).
    fn threshold(&self, against: Contactor) -> f32 {
        let mut speed = 100.0;
        loop {
            let (touches, _) = self.landing_on(speed, against);
            let share = self
                .failures(&touches)
                .iter()
                .map(|failure| {
                    let seam = self.structure.joints[failure.joint]
                        .seam()
                        .expect("a loaded internal joint of a breakable part is a bond");
                    match failure.cause {
                        Cause::Tension => failure.capacity / failure.demand,
                        Cause::Shear => {
                            let cohesion = seam.shear.cohesion;
                            let friction = failure.capacity - cohesion;
                            cohesion / (failure.demand - friction)
                        }
                        cause => {
                            unreachable!("a bonded part fails by tension or shear, not {cause:?}")
                        }
                    }
                })
                .fold(f32::INFINITY, f32::min);
            let lower = speed * share.powf(5.0 / 6.0);
            if lower.partial_cmp(&speed) != Some(std::cmp::Ordering::Less) {
                return speed; // No bond over (an infinite share), or no step f32 resolves.
            }
            speed = lower;
        }
    }
}

/// A SHORT DROP LANDS WHOLE: below the speed at which the field verdict first fails a bond (a
/// search on it, [`Part::threshold`]) the crumble cracks no bond and parts no joint, however much
/// energy the drop brings; just above it a bond cracks. The crumble's energy budget relies on it:
/// a mutant that spends a landing's energy on seams the field does not overload (the cheapest
/// anywhere) cracks the short drop.
#[test]
fn a_short_drop_lands_whole() {
    let part = released_part();
    let speed = part.threshold(Contactor::ground());
    let g = crate::physical_laws::gravity_mps2();
    let height = speed * speed / (2.0 * g);
    println!(
        "MEASURED threshold: a {:.0} kg part of {} chunks cracks from a {height:.3} m drop ({speed:.3} m/s, searched)",
        part.mass(),
        part.group.len()
    );
    assert!(speed.is_finite() && speed > 0.0, "the part has a threshold");
    let (short, energy) = part.landing(0.9 * speed);
    let result = part.crumble(&short, energy);
    assert!(result.cracked.is_empty() && result.separated.is_empty());
    assert_eq!(result.fragments, vec![part.group.clone()]);
    let (over, energy) = part.landing(1.1 * speed);
    assert!(!part.crumble(&over, energy).cracked.is_empty());
}

/// A FAR DROP CRACKS WHERE THE FORCE RUNS: the landing's first field cracks every bond it
/// overloads, and bonds no field reaches stay shut although the energy left would pay for each.
/// A mutant cracking by cost alone opens every seam; one ignoring the field cracks nothing.
#[test]
fn a_far_drop_cracks_only_where_the_force_runs() {
    let part = released_part();
    let (touches, energy) = part.landing(4.0 * part.threshold(Contactor::ground()));
    let result = part.crumble(&touches, energy);
    let first: Vec<usize> = part
        .failures(&touches)
        .iter()
        .filter(|failure| matches!(failure.cause, Cause::Tension | Cause::Shear))
        .map(|failure| failure.joint)
        .collect();
    assert!(!first.is_empty(), "a far drop overloads bonds");
    assert!(first.iter().all(|j| result.cracked.contains(j)));
    let left = energy - result.spent;
    assert!(
        (part.group.iter()).all(|&c| part.structure.chunks[c].material.grained().is_none()),
        "premise: the element bears alike every way, so each seam is read on its own plane and its \
         crack takes its area times its energy in the mode it cracks by (`Failure::work`)"
    );
    let shut = part
        .structure
        .joints
        .iter()
        .enumerate()
        .filter(|(j, joint)| {
            matches!(joint.b, Side::Chunk(b) if part.group.contains(&joint.a) && part.group.contains(&b))
                && !result.cracked.contains(j)
                && joint.seam().is_some_and(|seam| {
                    joint.area * seam.fracture_energy.max(seam.shear.energy) <= left
                })
        })
        .count();
    assert!(shut > 0, "bonds off the load path stay shut");
    println!(
        "MEASURED far drop: {} cracks, {} partings, {} fragments, {:.1} J of {energy:.0} J, work {}",
        result.cracked.len(),
        result.separated.len(),
        result.fragments.len(),
        result.spent,
        result.work
    );
}

/// A LANDING CRACKS ALIKE AT ANY PHYSICS STEP: the production adapter reads one plastic stop as
/// one blow `J = M v` and the held weight as a press, whatever its step, and the landing's force
/// comes from the contact's stiffness, not the step. So the same far landing read at 1/32, 1/64
/// and 1/128 s cracks the same bonds with the same energy. A force of `J / Δt` (the step's)
/// doubles with each halving and cracks more. Fixture: the lowest course's points share the
/// part's mass evenly, as a flat face's do.
#[test]
fn a_landing_cracks_alike_at_any_physics_step() {
    let part = released_part();
    let speed = 2.0 * part.threshold(Contactor::ground());
    let (mass, g) = (part.mass(), crate::physical_laws::gravity_mps2());
    let course = part.course();
    let share = mass / course.len() as f32;
    let read: Vec<(Vec<usize>, f32, Vec3)> = [1.0 / 32.0, DT, 1.0 / 128.0]
        .into_iter()
        .map(|dt: f32| {
            let points = course
                .iter()
                .map(|&i| part.point(i, speed, share, share * (speed + g * dt)))
                .collect();
            let (touches, energy) = part.read(&ContactTransfers::fixture(vec![points], dt));
            let force = touches.iter().map(|touch| touch.force).sum::<Vec3>();
            (part.crumble(&touches, energy).cracked, energy, force)
        })
        .collect();
    let (cracked, energy, force) = &read[0];
    assert!(!cracked.is_empty(), "the landing cracks");
    for (other, spent, pushed) in &read {
        assert_eq!(other, cracked);
        assert!((spent - energy).abs() <= 1e-4 * energy);
        assert!((*pushed - *force).length() <= 1e-4 * force.length());
    }
}

/// ONE BLOW, ONE PEAK, HOWEVER SAMPLED: one blow on one chunk, read as one point or split evenly
/// among four about the same centre, is one patch to the adapter, so it puts the same force there
/// and cracks the same bonds. A mutant converting each point's share alone raises the summed peak
/// by `n^(2/5)` (DERIVED from `P ∝ m^(3/5)`) and cracks more. Fixture: the lowest course's first
/// chunk, struck with the part's whole momentum.
#[test]
fn one_blow_cracks_alike_however_many_points_sample_it() {
    let part = released_part();
    let speed = 4.0 * part.threshold(Contactor::ground());
    let mass = part.mass();
    let i = part.course()[0];
    let read = |n: usize| {
        let points = (0..n)
            .map(|k| {
                let mut point = part.point(i, speed, mass, mass * speed / n as f32);
                if n > 1 {
                    let angle = std::f32::consts::TAU * k as f32 / n as f32;
                    point.point += 0.05 * Vec3::new(angle.cos(), 0.0, angle.sin());
                }
                point
            })
            .collect();
        part.read(&ContactTransfers::fixture(vec![points], DT))
    };
    let ((one, energy), (four, split)) = (read(1), read(4));
    let force = |touches: &[Touch]| touches.iter().map(|touch| touch.force).sum::<Vec3>();
    assert!((force(&one) - force(&four)).length() <= 1e-4 * force(&one).length());
    assert!((energy - split).abs() <= 1e-4 * energy);
    let cracked = part.crumble(&one, energy).cracked;
    assert!(!cracked.is_empty(), "the blow cracks");
    assert_eq!(cracked, part.crumble(&four, split).cracked);
}

/// A chunk of `structure` whose compliance differs from chunk `c`'s.
fn unlike(structure: &Structure, c: usize) -> usize {
    let own = Contactor::chunk(structure, c).compliance;
    (0..structure.chunks.len())
        .find(|&d| Contactor::chunk(structure, d).compliance != own)
        .expect("the house holds chunks of more than one material")
}

/// A chunk's share of a patch's energy against `against`, `c / (c + c_other)` ([`touches`]).
fn share(own: Contactor, against: Contactor) -> f32 {
    (own.compliance / (own.compliance + against.compliance)) as f32
}

/// ONE COLLISION, ONE BUDGET: two moving groups closing on each other each read the collision
/// from their own side, with its one effective mass `μ` and closing speed `v`; each may spend its
/// own compliance's share of the energy it dissipated, `½ μ v²`, and the two shares sum to it. A
/// mutant giving each side the whole spends it twice; one giving each the other's share spends it
/// once, each side the wrong part. Fixture: two chunks of unequal compliance, `μ` half the part's
/// mass, closing at 3 m/s.
#[test]
fn two_groups_colliding_spend_one_collisions_energy() {
    let part = released_part();
    let (c, d) = (part.group[0], unlike(&part.structure, part.group[0]));
    let (mass, speed) = (0.5 * part.mass(), 3.0);
    let (a, b) = (entity(GROUP), entity(GROUND));
    let side = |structure, own, body, theirs, normal: Vec3| ContactTransfer {
        reference: structure,
        reference_collider: own,
        other: body,
        other_collider: theirs,
        point: part.structure.chunks[c].centroid,
        normal,
        impulse: normal * mass * speed,
        effective_mass: mass,
        closing_speed: speed,
        friction: 0.0,
    };
    let transfers = ContactTransfers::fixture(
        vec![
            vec![side(a, collider(c), b, collider(d), Vec3::X)],
            vec![side(b, collider(d), a, collider(c), Vec3::NEG_X)],
        ],
        DT,
    );
    let landings = landings(&transfers, |body| (body == a || body == b).then_some(0.0));
    assert_eq!(landings.len(), 2, "each side lands");
    let spent = |body: Entity, own: usize, theirs: usize| {
        let against = Contactor::chunk(&part.structure, theirs);
        let energy = touches(
            &part.structure,
            Transform::IDENTITY,
            &landings[&body],
            |_| own,
            |_| against,
        )
        .1;
        (
            energy,
            share(Contactor::chunk(&part.structure, own), against),
        )
    };
    let dissipated = 0.5 * mass * speed * speed;
    let sides = [spent(a, c, d), spent(b, d, c)];
    for (energy, share) in sides {
        assert!((energy - dissipated * share).abs() <= 1e-4 * dissipated);
    }
    let total: f32 = sides.iter().map(|side| side.0).sum();
    assert!((total - dissipated).abs() <= 1e-4 * dissipated);
}

/// A GROUP SPENDS ITS COMPLIANCE SHARE AGAINST ANY SIDE: a patch's `½ J v` leaves the group its
/// struck chunk's [`share`] against the side it meets, each side [`meets`] names read from its
/// owner; a rigid side's zero compliance leaves it the whole. The landing's crack budget relies
/// on it: a mutant reading a side by the wrong owner (the ground as rigid, an element as the
/// ground) fails that side's row; one giving the whole against a side that is no moving group, or
/// the other side's share, spends the wrong part; one taking one chunk's compliance for a whole
/// landing misprices the unlike patch. Fixture: the part's first chunk struck once with its own
/// mass at 3 m/s, an element and a moving chunk of the house's two materials apart; then that
/// chunk and one of the other material struck together on the ground.
#[test]
fn a_group_spends_its_compliance_share_against_any_side() {
    let part = released_part();
    let breakage = Breakage::new(shipped_house(), 1);
    let (c, d) = (part.group[0], unlike(&part.structure, part.group[0]));
    let (own, theirs) = (
        Contactor::chunk(&part.structure, c),
        Contactor::chunk(&breakage.live.structure, d),
    );
    let k = (0..breakage.kind.asset.elements.len())
        .find(|&k| breakage.kind.element_face(k).compliance != theirs.compliance)
        .expect("the house holds elements of more than one material");
    let (element, chunk) = (
        Element(u16::try_from(k).unwrap()),
        ChunkCollider(u16::try_from(d).unwrap()),
    );
    let (mass, speed) = (part.structure.chunks[c].mass, 3.0);
    let whole = 0.5 * mass * speed * speed;
    let point = part.point(0, speed, mass, mass * speed);
    let spent = |points: Vec<ContactTransfer>, against: Contactor| {
        let transfers = ContactTransfers::fixture(vec![points], DT);
        let landings = landings(&transfers, |body| (body == entity(GROUP)).then_some(0.0));
        let chunk = |id: Entity| if id == collider(d) { d } else { c };
        touches(
            &part.structure,
            Transform::IDENTITY,
            &landings[&entity(GROUP)],
            chunk,
            |_| against,
        )
        .1
    };
    let sides = [
        (
            "the ground",
            meets(None, None, true, None),
            Contactor::ground(),
        ),
        ("a hull", meets(None, None, false, None), Contactor::RIGID),
        (
            "a placed element",
            meets(None, Some(&element), true, Some(&breakage)),
            breakage.kind.element_face(k),
        ),
        (
            "a moving group's chunk",
            meets(Some(&chunk), None, false, Some(&breakage)),
            theirs,
        ),
    ];
    for (name, against, expected) in sides {
        assert_eq!(against, expected, "{name}");
        let (energy, expected) = (spent(vec![point], against), whole * share(own, against));
        assert!(
            (energy - expected).abs() <= 1e-5 * whole,
            "{name}: spent {energy} J of {whole} J, its share {expected} J"
        );
    }
    let ground = Contactor::ground();
    let unlike_point = ContactTransfer {
        reference_collider: collider(d),
        ..point
    };
    let energy = spent(vec![point, unlike_point], ground);
    let expected = whole * (share(own, ground) + share(theirs, ground));
    assert!(
        (energy - expected).abs() <= 1e-5 * expected,
        "two unlike chunks: spent {energy} J of {expected} J"
    );
}

/// A LANDING ON AN ELEMENT THAT NEVER BREAKS meets its substance's face, read from the admitted
/// material data: the element has no law chunk to read one from. A mutant reading its first chunk
/// panics on the server. Fixture: the shipped house with its wood made of a steel, which never
/// breaks.
#[test]
fn a_landing_on_an_element_that_never_breaks_meets_its_substance() {
    let kind =
        std::sync::Arc::new(crate::construction::tests::shipped_house_of("Wood", "RHA").unwrap());
    let breakage = Breakage::new(kind.clone(), 1);
    let steel = (0..kind.asset.elements.len())
        .find(|&k| kind.layout.elements[k].is_none())
        .expect("the steel elements never break");
    let element = Element(u16::try_from(steel).unwrap());
    assert_eq!(
        meets(None, Some(&element), false, Some(&breakage)),
        kind.element_face(steel)
    );
}

/// SOFT GROUND CRACKS LESS: the Hertz peak scales as `E*^(2/5)` (DERIVED), and the ground's
/// stiffness data is below a rigid body's, so its onset speed ([`Part::threshold`]) lies above the
/// rigid floor's; a landing between the two, their geometric mean, cracks bonds on the rigid floor
/// and none on the ground. A mutant ignoring the other side's stiffness cracks both alike.
#[test]
fn a_landing_on_soft_ground_cracks_less_than_on_stiff() {
    let part = released_part();
    let chunk = Contactor::chunk(&part.structure, part.group[0]);
    let ground = Contactor::ground();
    let ratio = ((chunk.compliance + Contactor::RIGID.compliance)
        / (chunk.compliance + ground.compliance))
        .powf(0.4);
    assert!(ratio < 1.0, "the ground is softer than a rigid floor");
    let (rigid, soft) = (part.threshold(Contactor::RIGID), part.threshold(ground));
    assert!(
        soft > rigid,
        "the ground's onset {soft} m/s, the rigid floor's {rigid} m/s"
    );
    let speed = (rigid * soft).sqrt();
    let (stiff, energy) = part.landing_on(speed, Contactor::RIGID);
    let (yielding, _) = part.landing_on(speed, ground);
    let peak = |touches: &[Touch]| touches[0].force.length();
    assert!((peak(&yielding) / peak(&stiff) - ratio as f32).abs() < 1e-3);
    assert!(!part.crumble(&stiff, energy).cracked.is_empty());
    assert!(part.crumble(&yielding, energy).cracked.is_empty());
}

/// THE ENERGY LAW: the cracks absorb at most the energy the landing dissipated, the most
/// overloaded first, and stop at the first the rest cannot pay; with enough energy every failure
/// of the field happens. Each crack is priced here from the seam data alone, `G_I A` for tension
/// and `G_II A` for shear (a parting costs nothing), so a mutant overspending, undercharging,
/// swapping the modes or judging cheapest first breaks it.
#[test]
fn the_cracks_absorb_at_most_the_energy_the_landing_dissipated() {
    let part = released_part();
    let price = |failure: &Failure| {
        let joint = &part.structure.joints[failure.joint];
        let seam = joint
            .seam()
            .expect("a failing joint of a bonded part is a bond");
        match failure.cause {
            Cause::Tension => seam.fracture_energy * joint.area,
            Cause::Shear => seam.shear.energy * joint.area,
            _ => 0.0,
        }
    };
    let seam = part.structure.joints[0].seam().expect("a bonded part");
    assert_ne!(
        seam.fracture_energy, seam.shear.energy,
        "the modes price apart"
    );
    let (touches, _) = part.landing(4.0 * part.threshold(Contactor::ground()));
    let mut failures = part.failures(&touches);
    failures.sort_by(|a, b| {
        overload(b)
            .total_cmp(&overload(a))
            .then(a.joint.cmp(&b.joint))
    });
    let total: f32 = failures.iter().map(price).sum();
    assert!(total > 0.0, "the field cracks bonds");
    for share in [0.0, 0.25, 0.5, 1.0, 2.0] {
        let energy = total * share;
        let result = part.crumble(&touches, energy);
        assert!(
            result.spent <= energy,
            "{share}: {} of {energy} J",
            result.spent
        );
        let mut spent = 0.0;
        let expected: Vec<usize> = failures
            .iter()
            .map_while(|failure| {
                let work = price(failure);
                (spent + work <= energy).then(|| {
                    spent += work;
                    failure
                })
            })
            .filter(|failure| matches!(failure.cause, Cause::Tension | Cause::Shear))
            .map(|failure| failure.joint)
            .collect();
        // Within the landing's first field the cracks are its failures' prefix; energy left over
        // past it pays the cracks of the field that moves off them, after it.
        if share <= 1.0 {
            assert_eq!(
                result.cracked, expected,
                "{share}: the most overloaded first"
            );
            assert!(
                (result.spent - spent).abs() <= 1e-5 * total,
                "{share}: spent {} J, priced {spent} J",
                result.spent
            );
        } else {
            assert_eq!(result.cracked[..expected.len()], expected[..], "{share}");
        }
    }
}
