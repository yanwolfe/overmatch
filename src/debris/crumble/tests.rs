//! Crumble invariants in the game's environment destruction model (game
//! state only). Asset-backed fixtures select members by construction properties; inline
//! fixtures state their geometry and material inputs.

use super::*;
use crate::construction::fracture::Footing;
use crate::construction::fracture::parts::Designs;
use crate::construction::tests::{shipped_house, shipped_kinds};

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
    breakage: Breakage,
    structure: Structure,
    state: State,
    group: ChunkGroup,
    low: Vec<f32>,
    designs: Designs,
}

fn released_part() -> Part {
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
        breakage,
    }
}

/// One physics step's reading of `points`, each its own constraint, on a group standing in its
/// construction's frame ([`Landing::blow`] reads the group's mass from its chunks) against `other`.
fn reading_on(points: &[ContactTransfer], other: BodyAtStep, dt: f32) -> ContactTransfers {
    let groups = (points.iter())
        .map(|&point| (vec![point], [BodyAtStep::STILL, other]))
        .collect();
    ContactTransfers::struck(groups, dt)
}

/// [`reading_on`] a body no contact moves.
fn reading(points: Vec<ContactTransfer>, dt: f32) -> ContactTransfers {
    reading_on(&points, BodyAtStep::STILL, dt)
}

/// The landing on `body` in `transfers`, as the production adapter reads it at rest speed zero.
fn landing_of(transfers: &ContactTransfers, body: Entity) -> Landing {
    let touched = touched(transfers, |other| (other == body).then_some(0.0));
    let (rest, met) = &touched[&body];
    Landing::of(*rest, met, transfers.dt()).expect("the fixture strikes")
}

/// What `face` is to a patch, with no joints of its own.
fn bare(face: Contactor) -> Met {
    Met {
        face,
        jointed: false,
    }
}

/// Chunks `group` as a landing's stops read them, standing in the construction's frame.
fn masses(breakage: &Breakage, group: &[usize]) -> Vec<Mass> {
    (group.iter())
        .map(|&c| {
            let centroid = breakage.live.structure.chunks[c].centroid;
            Mass::of(
                breakage.occupied_mass(c),
                centroid,
                Vec3::ZERO,
                Quat::IDENTITY,
            )
        })
        .collect()
}

/// A level ground contact under chunk `c` at `at`, closing at `speed` m/s, the solver having moved
/// `moved` N·s through it.
fn under(c: usize, at: Vec3, speed: f32, moved: f32) -> ContactTransfer {
    ContactTransfer {
        reference: entity(GROUP),
        reference_collider: collider(c),
        other: entity(GROUND),
        other_collider: entity(GROUND),
        point: at,
        normal: Vec3::NEG_Y,
        impulse: Vec3::NEG_Y * moved,
        // The reading's own; the law reads the bodies.
        effective_mass: 1.0,
        gap: 0.0,
        closing_speed: speed,
        friction: 0.0,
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
    fn landing(&self, speed: f32) -> Blow {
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

    /// [`under`] chunk `group[i]` at its lowest point.
    fn point(&self, i: usize, speed: f32, moved: f32) -> ContactTransfer {
        let c = self.group[i];
        let centroid = self.structure.chunks[c].centroid;
        under(
            c,
            Vec3::new(centroid.x, self.low[i], centroid.z),
            speed,
            moved,
        )
    }

    /// The points a solver's plastic stop leaves on chunks `struck` (by index into the group) at
    /// `speed` m/s: the stop's impulses ([`Strikes::whole`]), and over `dt` s the part's weight
    /// on the same points.
    fn stopped(&self, struck: &[usize], speed: f32, dt: f32) -> Vec<ContactTransfer> {
        let even = self.mass() * speed / struck.len() as f32;
        let points = |moved: &[f64]| -> Vec<ContactTransfer> {
            (struck.iter().zip(moved))
                .map(|(&i, &moved)| self.point(i, speed, moved as f32))
                .collect()
        };
        let transfers = reading(points(&vec![f64::from(even); struck.len()]), dt);
        let landing = landing_of(&transfers, entity(GROUP));
        let strikes = landing.strikes(masses(&self.breakage, &self.group), struck);
        let (stop, _) = strikes.whole(&landing.shared());
        let weight = f64::from(1.0 + crate::physical_laws::gravity_mps2() * dt / speed);
        points(&(stop.impulses.iter().map(|moved| moved * weight)).collect::<Vec<_>>())
    }

    /// The blow the production adapter ([`Landing::of`], [`Landing::blow`]) reads from `transfers` on
    /// the chunks `group` of the part, as a moving group at rest speed zero, against `against`.
    fn read_on(&self, transfers: &ContactTransfers, group: &[usize], against: Contactor) -> Blow {
        let ids: BTreeMap<Entity, usize> = group.iter().map(|&c| (collider(c), c)).collect();
        let (blow, _) = landing_of(transfers, entity(GROUP)).blow(
            &self.structure,
            (group, Vec3::ZERO),
            transfers.dt(),
            |c| self.breakage.occupied_mass(c),
            |collider| ids[&collider],
            |_| bare(against),
        );
        blow
    }

    /// [`Self::read_on`] of the whole part on the ground.
    fn read(&self, transfers: &ContactTransfers) -> Blow {
        self.read_on(transfers, &self.group, Contactor::ground())
    }

    /// A flat landing on `against` at `speed` m/s: the part stopped on its lowest course
    /// ([`Self::course`]) in one shipped tick.
    fn landing_on(&self, speed: f32, against: Contactor) -> Blow {
        let points = self.stopped(&self.course(), speed, DT);
        self.read_on(&reading(points, DT), &self.group, against)
    }

    fn crumble(&self, blow: &Blow) -> Crumble {
        crumble(
            &self.structure,
            &self.state,
            &self.designs,
            &self.group,
            blow,
        )
    }

    /// The failures of the landing's first field under `blow`, before any crack's energy is judged.
    fn failures(&self, blow: &Blow) -> Vec<Failure> {
        Assessment::landing(
            &self.designs,
            &self.structure,
            &mut self.state.clone(),
            &loads(&blow.presses, |_| 1.0),
            &loads(&blow.knocks, |_| 1.0),
            &[(self.group.clone(), blow.strain)],
        )
        .failures
    }

    /// The least speed at which a flat landing on `against` fails a bond by the field verdict
    /// ([`Part::failures`]), m/s: a search on that verdict, so the speed is the verdict's own
    /// onset, not a derivation independent of it. Its step assumes the free part's field linear in
    /// the contact force (uniform gravity cancels, and the press beside the knock is small): a
    /// tension crack starts at the force share
    /// `k = σ_t / σ`, a shear crack, where `τ = c + μ p`, at `k = c / (τ − μ p)`. The Hertz
    /// peak grows as `(m v²)^(3/5)`, and a knock its blow's energy bounds as `v`, slower: so the
    /// speed falls by `k^(5/6)`, to the named mode's own speed or short of it,
    /// until no bond is over or f32 no longer resolves the step (a mode read at its own speed is
    /// over by rounding alone).
    fn threshold(&self, against: Contactor) -> f32 {
        let mut speed = 100.0;
        loop {
            let blow = self.landing_on(speed, against);
            let share = self
                .failures(&blow)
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
    let result = part.crumble(&part.landing(0.9 * speed));
    assert!(result.cracked.is_empty() && result.separated.is_empty());
    assert_eq!(result.fragments, vec![part.group.clone()]);
    assert!(!part.crumble(&part.landing(1.1 * speed)).cracked.is_empty());
}

/// A FAR DROP CRACKS WHERE THE FORCE RUNS: the landing's first cracks are the bonds its first
/// field overloads, every one and no other, although the energy would pay for the rest. What they
/// leave is solved again, and may crack whole. A mutant cracking by cost alone starts elsewhere;
/// one ignoring the field cracks nothing.
#[test]
fn a_far_drops_first_cracks_are_its_first_fields() {
    let part = released_part();
    let blow = part.landing(4.0 * part.threshold(Contactor::ground()));
    let energy = blow.energy;
    let result = part.crumble(&blow);
    let mut first: Vec<usize> = part
        .failures(&blow)
        .iter()
        .filter(|failure| matches!(failure.cause, Cause::Tension | Cause::Shear))
        .map(|failure| failure.joint)
        .collect();
    assert!(!first.is_empty(), "a far drop overloads bonds");
    first.sort_unstable();
    let mut opened: Vec<usize> = result.cracked.iter().copied().take(first.len()).collect();
    opened.sort_unstable();
    assert_eq!(opened, first, "the first cracks are the first field's");
    assert!(
        (part.group.iter()).all(|&c| part.structure.chunks[c].material.grained().is_none()),
        "premise: the element bears alike every way, so each seam is read on its own plane and its \
         crack takes its area times its energy in the mode it cracks by (`Failure::work`)"
    );
    // Per bond its field leaves shut: what the crack would cost, J.
    let shut: Vec<f32> = part
        .structure
        .joints
        .iter()
        .enumerate()
        .filter(|(j, joint)| {
            matches!(joint.b, Side::Chunk(b) if part.group.contains(&joint.a) && part.group.contains(&b))
                && !first.contains(j)
        })
        .filter_map(|(_, joint)| {
            let seam = joint.seam()?;
            Some(joint.area * seam.fracture_energy.max(seam.shear.energy))
        })
        .collect();
    assert!(!shut.is_empty(), "the first field leaves bonds shut");
    assert!(
        result.spent + shut.iter().sum::<f32>() <= energy,
        "energy is no reason they stay shut"
    );
    println!(
        "MEASURED far drop: {} cracks, {} partings, {} fragments, {:.1} J of {energy:.0} J, work {}",
        result.cracked.len(),
        result.separated.len(),
        result.fragments.len(),
        result.spent,
        result.work
    );
}

/// The whole force a blow puts on its group, N, its knocks unscaled.
fn total(blow: &Blow) -> Vec3 {
    (blow.presses.iter().chain(&blow.knocks))
        .map(|touch| touch.force)
        .sum()
}

/// A LANDING CRACKS ALIKE AT ANY PHYSICS STEP: the production adapter reads one plastic stop as
/// one blow and the held weight as a press, whatever its step, and the landing's force comes from
/// the contact's stiffness, not the step. So the same far landing read at 1/32, 1/64 and 1/128 s
/// cracks the same bonds with the same energy. A force of `J / Δt` (the step's) doubles with each
/// halving and cracks more, and so does any of the blow left in the press.
#[test]
fn a_landing_cracks_alike_at_any_physics_step() {
    let part = released_part();
    let speed = 2.0 * part.threshold(Contactor::ground());
    let course = part.course();
    let read: Vec<(Vec<usize>, f32, Vec3)> = [1.0 / 32.0, DT, 1.0 / 128.0]
        .into_iter()
        .map(|dt: f32| {
            let blow = part.read(&reading(part.stopped(&course, speed, dt), dt));
            (part.crumble(&blow).cracked, blow.energy, total(&blow))
        })
        .collect();
    let (cracked, energy, force) = &read[0];
    assert!(!cracked.is_empty(), "the landing cracks");
    for (other, spent, pushed) in &read {
        assert_eq!(other, cracked);
        // A longer step hands the stop more weight to share, so its sharing differs a little.
        assert!((spent - energy).abs() <= 1e-2 * energy);
        assert!((*pushed - *force).length() <= 1e-2 * force.length());
    }
}

/// ONE BLOW, ONE PEAK, HOWEVER SAMPLED: one blow on one chunk's face, read at its four corners or
/// at those and the middles of its sides, is one patch to the adapter, so it puts the same force
/// there and cracks the same bonds. A mutant converting each point's share alone raises the summed
/// peak by `n^(2/5)` (DERIVED from `P ∝ m^(3/5)`) and cracks more. Fixture: the lowest course's
/// first chunk, stopped there alone on a face 0.1 m wide.
#[test]
fn one_blow_cracks_alike_however_many_points_sample_it() {
    let part = released_part();
    let speed = 4.0 * part.threshold(Contactor::ground());
    let i = part.course()[0];
    let stopped = part.stopped(&[i], speed, DT)[0];
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    let sides = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    let read = |places: &[(f32, f32)]| {
        let points = (places.iter())
            .map(|&(x, z)| ContactTransfer {
                impulse: stopped.impulse / places.len() as f32,
                point: stopped.point + 0.05 * Vec3::new(x, 0.0, z),
                ..stopped
            })
            .collect();
        part.read(&reading(points, DT))
    };
    let (four, eight) = (read(&corners), read(&[corners, sides].concat()));
    assert_eq!((four.knocks.len(), eight.knocks.len()), (1, 1));
    assert!((total(&four) - total(&eight)).length() <= 1e-3 * total(&four).length());
    assert!((four.energy - eight.energy).abs() <= 1e-3 * four.energy);
    let cracked = part.crumble(&four).cracked;
    assert!(!cracked.is_empty(), "the blow cracks");
    assert_eq!(cracked, part.crumble(&eight).cracked);
}

/// FRICTION KEEPS ITS PROPORTION TO THE PUSH IT RODE ON: a point that struck with a sliding
/// friction puts a knock along its whole impulse, and leaves to the press only what the weight's
/// share of that impulse is. A mutant that presses all the friction puts `J_t / Δt` there, which
/// the blow's energy never bounds. Fixture: friction at half the push.
#[test]
fn a_blows_friction_rides_its_knock() {
    let part = released_part();
    let speed = 3.0;
    let mut points = part.stopped(&part.course()[..1], speed, DT);
    let slid = Vec3::new(0.5, -1.0, 0.0);
    points[0].impulse = slid * points[0].impulse.length();
    let impulse = points[0].impulse;
    let blow = part.read(&reading(points, DT));
    assert_eq!((blow.knocks.len(), blow.presses.len()), (1, 1));
    let (knock, press) = (blow.knocks[0].force, blow.presses[0].force);
    assert!((knock.normalize() + slid.normalize()).length() < 1e-3);
    let fall = crate::physical_laws::gravity_mps2() * DT;
    let weight = -impulse / DT * (fall / (speed + fall));
    assert!(
        (press - weight).length() <= 1e-2 * weight.length(),
        "the press is {press} N, the weight's {weight} N"
    );
}

/// A member's lengths: the shipped library's grained element of most chunks in one row, each
/// chunk's centroid level with the others', freed whole.
fn member() -> (Breakage, Vec<usize>) {
    let (kind, e) = shipped_kinds()
        .flat_map(|kind| (0..kind.layout.elements.len()).map(move |e| (kind, e)))
        .filter(|(kind, e)| {
            kind.layout.chunks_of(*e).all(|c| {
                let chunk = &kind.structure.chunks[c];
                chunk.material.grained().is_some()
                    && kind.structure.footing(c) == Footing::Clear
                    && (chunk.centroid.y
                        - kind.structure.chunks[kind.layout.chunks_of(*e).start]
                            .centroid
                            .y)
                        .abs()
                        < 1e-3
            })
        })
        .max_by_key(|(kind, e)| kind.layout.chunks_of(*e).len())
        .expect("a shipped construction holds a level member cut in lengths");
    let chunks: Vec<usize> = kind.layout.chunks_of(e).collect();
    assert!(chunks.len() > 2, "fixture: the member has several lengths");
    (Breakage::new(kind.clone(), 1), chunks)
}

/// The blow a member takes from `points` on `against`, met as `met`.
fn strike_met(
    (breakage, chunks): &(Breakage, Vec<usize>),
    points: &[ContactTransfer],
    against: BodyAtStep,
    met: Met,
) -> Blow {
    let transfers = reading_on(points, against, DT);
    let ids: BTreeMap<Entity, usize> = chunks.iter().map(|&c| (collider(c), c)).collect();
    let (blow, _) = landing_of(&transfers, entity(GROUP)).blow(
        &breakage.live.structure,
        (chunks, Vec3::ZERO),
        DT,
        |c| breakage.occupied_mass(c),
        |collider| ids[&collider],
        |_| met,
    );
    blow
}

/// [`strike_met`] on the ground.
fn strike(
    member: &(Breakage, Vec<usize>),
    points: &[ContactTransfer],
    against: BodyAtStep,
) -> Blow {
    strike_met(member, points, against, bare(Contactor::ground()))
}

/// Chunks `group` as one rigid body, summed here apart from the law's own: kg, centre of mass (m)
/// and its inertia about the level axis across `along` (kg m²).
fn rigid(breakage: &Breakage, group: &[usize], along: DVec3) -> (f64, DVec3, f64) {
    let about = along.cross(DVec3::Y).normalize();
    let (mut kg, mut moment) = (0.0, DVec3::ZERO);
    for &c in group {
        let m = f64::from(breakage.occupied_mass(c).mass);
        kg += m;
        moment += centre(breakage, c).as_dvec3() * m;
    }
    let middle = moment / kg;
    let inertia = (group.iter())
        .map(|&c| {
            let matter = breakage.occupied_mass(c);
            let own = matter.angular_inertia_tensor().to_mat3().as_dmat3();
            let arm = (centre(breakage, c).as_dvec3() - middle).cross(about);
            about.dot(own * about) + f64::from(matter.mass) * arm.length_squared()
        })
        .sum();
    (kg, middle, inertia)
}

/// The energy (J) a plastic stop of [`rigid`] takes at `at` under `speed` m/s: `½ v² / (1/M + x²/I)`
/// (DERIVED).
fn stop_energy(
    (kg, middle, inertia): (f64, DVec3, f64),
    at: DVec3,
    along: DVec3,
    speed: f64,
) -> f64 {
    let x = (at - middle).dot(along);
    0.5 * speed * speed / (1.0 / kg + x * x / inertia)
}

/// Chunk `c`'s centre of mass, m.
fn centre(breakage: &Breakage, c: usize) -> Vec3 {
    breakage.live.structure.chunks[c].centroid + breakage.occupied_mass(c).center_of_mass
}

/// A PIECE THAT LANDS FLAT STRAINS NO JOINT: each length stops itself, so the blow hands the
/// joints nothing, however the solver shared it among a face's corners, those it never pushed
/// included. A mutant that stops a length at the centre of its corners' pushes, or at the pushed
/// corners alone, has it turn, and hands the joints what it kept. Struck under its middle length
/// alone, the same member hands them most of its energy, and ground still 7 cm under the rest
/// changes nothing; a mutant that lands every point within reach has the flat landing there too.
/// Fixture: 3 m/s, a length's corners 0.2 m by 0.1 m about its centre.
#[test]
fn a_flat_landing_strains_no_joint() {
    let member = member();
    let (breakage, chunks) = &member;
    let speed = 3.0;
    let mass = |c: usize| breakage.occupied_mass(c).mass;
    let grain = (centre(breakage, chunks[1]) - centre(breakage, chunks[0])).normalize();
    let across = grain.cross(Vec3::Y).normalize();
    // Four corners a length, their pushes `shares` of its own momentum.
    let face = |c: usize, shares: [f32; 4]| {
        let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
        std::array::from_fn::<_, 4, _>(|k| {
            let at = grain * 0.1 * corners[k].0 + across * 0.05 * corners[k].1;
            let moved = mass(c) * speed * shares[k];
            under(c, centre(breakage, c) + at, speed, moved)
        })
    };
    let flat: Vec<_> = (chunks.iter().enumerate())
        .flat_map(|(i, &c)| {
            // The last length's stop falls to the others.
            let shares = match i {
                _ if i + 1 == chunks.len() => [0.0; 4],
                _ if i.is_multiple_of(2) => [0.9, 0.5, 0.0, 0.0],
                _ => [0.0, 0.2, 0.8, 0.0],
            };
            face(c, shares)
        })
        .collect();
    let whole: f32 = chunks.iter().map(|&c| mass(c)).sum();
    let energy = f64::from(0.5 * whole * speed * speed);
    let blow = strike(&member, &flat, BodyAtStep::STILL);
    assert!(
        blow.strain <= 1e-3 * energy,
        "a flat landing hands the joints {} J of {energy} J",
        blow.strain
    );
    let middle = chunks[chunks.len() / 2];
    let mut points = vec![under(
        middle,
        centre(breakage, middle),
        speed,
        whole * speed,
    )];
    let alone = strike(&member, &points, BodyAtStep::STILL).strain;
    assert!(
        alone > 0.25 * energy,
        "a blow under the middle hands the joints {alone} J of {energy} J"
    );
    for &c in chunks.iter().filter(|&&c| c != middle) {
        points.extend(face(c, [0.0; 4]).map(|point| ContactTransfer {
            gap: 0.07,
            other: entity(GROUND + 1),
            other_collider: entity(GROUND + 1),
            ..point
        }));
    }
    let over_ground = strike(&member, &points, BodyAtStep::STILL).strain;
    assert!((over_ground - alone).abs() <= 1e-9 * alone);
    // The same ground as the block under the middle: due later than it, so still clear.
    for point in &mut points {
        (point.other, point.other_collider) = (entity(GROUND), entity(GROUND));
    }
    let one_ground = strike(&member, &points, BodyAtStep::STILL).strain;
    assert!((one_ground - alone).abs() <= 1e-9 * alone);
}

/// WHAT A RESTING END ANSWERS RIDES THE KNOCK: a member whose one end rests as the other lands at
/// `v` presses with its weight alone, and its resting end pushes in proportion to its part of the
/// stop, however the solver shared that end's push among its points and whether the end is still or
/// barely closing. A mutant that leaves the resting points out of the stop presses there with their
/// reaction over the step, some `M v / 6 Δt`, which no energy bounds; one that gives them no peak
/// drops it; one that reads a resting point alone presses with what its neighbour should have
/// moved; one that takes any closing point for a strike presses with part of the reaction.
/// Fixture: the member's end lengths, struck at their centres, level at 3 m/s, the resting one on
/// two points 0.1 m apart, the solver having moved the stop and half the weight at each end.
#[test]
fn a_resting_ends_reaction_is_no_press() {
    let member = member();
    let (breakage, chunks) = &member;
    let speed = 3.0;
    let ends = [chunks[0], chunks[chunks.len() - 1]];
    let span = (centre(breakage, ends[1]) - centre(breakage, ends[0])).as_dvec3();
    let (long, along) = (span.length(), span.normalize());
    let (kg, middle, inertia) = rigid(breakage, chunks, along);
    // DERIVED: it turns about the resting end at `v / (a + b)`, `a` and `b` the ends' levers about
    // its centre of mass, so `J_a + J_b = M v a / (a + b)` and `J_b b − J_a a = I v / (a + b)`.
    // The lengths differ, so that centre is off the ends' middle.
    let a = (middle - centre(breakage, ends[0]).as_dvec3()).dot(along);
    let turning = f64::from(speed) / long;
    let (slow, turn) = (kg * turning * a, inertia * turning);
    let stops = [(slow * (long - a) - turn) / long, (slow * a + turn) / long];
    let weight = kg * f64::from(crate::physical_laws::gravity_mps2());
    let across = along.cross(DVec3::Y).normalize().as_vec3() * 0.05;
    for (closing, sharing) in [(0.0, [0.5, 0.5]), (1e-3, [0.5, 0.5]), (0.0, [0.9, 0.1])] {
        let moved = stops.map(|stop| (stop + weight * f64::from(DT) / 2.0) as f32);
        let points = [
            under(
                ends[0],
                centre(breakage, ends[0]) + across,
                closing,
                moved[0] * sharing[0],
            ),
            under(
                ends[0],
                centre(breakage, ends[0]) - across,
                closing,
                moved[0] * sharing[1],
            ),
            under(ends[1], centre(breakage, ends[1]), speed, moved[1]),
        ];
        let blow = strike(&member, &points, BodyAtStep::STILL);
        let pressed: f64 = (blow.presses.iter())
            .map(|touch| f64::from(touch.force.length()))
            .sum();
        assert!(
            (pressed / weight - 1.0).abs() <= 0.02,
            "{closing} m/s, {sharing:?}: it presses with {pressed} N, and weighs {weight} N"
        );
        let [resting, falling] = [0, 1].map(|k| f64::from(blow.knocks[k].force.length()));
        let part = stops[0] / stops[1];
        assert!(
            (resting / falling / part - 1.0).abs() <= 0.02,
            "{closing} m/s, {sharing:?}: the resting end takes {resting} N of the falling one's \
             {falling} N, not {part} of it"
        );
    }
}

/// A STEP THAT ENDS INSIDE THE STOP BRINGS WHAT IT REACHED: a member struck under its middle length
/// alone, the solver having moved half its stop, brings `s (2 − s)` of the stop's energy at `s` of
/// its impulse (DERIVED) and presses with nothing. A mutant that credits the whole stop charges the
/// next step's again.
#[test]
fn a_step_that_ends_inside_the_stop_brings_its_part() {
    let member = member();
    let (breakage, chunks) = &member;
    let speed = 3.0;
    let middle = chunks[chunks.len() / 2];
    let at = centre(breakage, middle);
    let span = centre(breakage, chunks[chunks.len() - 1]) - centre(breakage, chunks[0]);
    let along = span.as_dvec3().normalize();
    let taken = stop_energy(
        rigid(breakage, chunks, along),
        at.as_dvec3(),
        along,
        f64::from(speed),
    );
    let impulse = (2.0 * taken / f64::from(speed)) as f32;
    let [whole, half] = [1.0, 0.5].map(|part| {
        strike(
            &member,
            &[under(middle, at, speed, impulse * part)],
            BodyAtStep::STILL,
        )
    });
    assert!((half.strain - 0.75 * whole.strain).abs() <= 1e-2 * whole.strain);
    assert!((half.energy - 0.75 * whole.energy).abs() <= 1e-2 * whole.energy);
    let pressed = half.presses[0].force.length() * DT;
    assert!(pressed <= 1e-2 * impulse, "it presses with {pressed} N s");
}

/// A FRAGMENT STORES WHAT ITS OWN STOP HANDS IT: cut beside the length it was struck under, a
/// member's struck side is handed that side's stop less the struck length's own, and the side
/// nothing touches is handed none. The cracks after a landing's first pass rely on it: a mutant
/// that shares the whole's strain by mass hands this side several times that. Then a landing
/// fast enough to cut it goes on past its first pass and spends no more than its joints stored and
/// its contact left them.
#[test]
fn a_fragment_stores_what_its_own_stop_hands_it() {
    let member = member();
    let (breakage, chunks) = &member;
    let speed = 3.0;
    let k = chunks.len() / 2;
    let at = centre(breakage, chunks[k]);
    let span = centre(breakage, chunks[chunks.len() - 1]) - centre(breakage, chunks[0]);
    let along = span.as_dvec3().normalize();
    let mass: f32 = chunks.iter().map(|&c| breakage.occupied_mass(c).mass).sum();
    let hit = |speed: f32| {
        let point = under(chunks[k], at, speed, mass * speed);
        strike_met(&member, &[point], BodyAtStep::STILL, bare(Contactor::RIGID))
    };
    let blow = hit(speed);
    let sides = [&chunks[..k], &chunks[k..]].map(|side| ChunkGroup::new(side.to_vec()));
    let (handed, _) = blow.pieces.handed(&sides);
    let taken = |group: &[usize]| {
        let body = rigid(breakage, group, along);
        stop_energy(body, at.as_dvec3(), along, f64::from(speed))
    };
    let expected = taken(&chunks[k..]) - taken(&chunks[k..=k]);
    assert_eq!(handed[0], 0.0, "nothing touches it");
    assert!(
        (handed[1] - expected).abs() <= 1e-2 * expected,
        "handed {} J, its own stop {expected} J",
        handed[1]
    );
    assert!(handed[1] < blow.strain, "a cut only frees it");
    let blow = hit(5.0 * speed); // Fixture: fast enough to cut it.
    let structure = &breakage.live.structure;
    let mut state = breakage.live.state.clone();
    state.retain_group(&ChunkGroup::new(chunks.clone()));
    for (j, joint) in structure.joints.iter().enumerate() {
        let inside = |c: usize| chunks.contains(&c);
        // Released: only its own seams hold.
        state.separated[j] |= !(inside(joint.a) && matches!(joint.b, Side::Chunk(b) if inside(b)));
    }
    let result = crumble(
        structure,
        &state,
        &breakage.kind.equilibrium.designs,
        &ChunkGroup::new(chunks.clone()),
        &blow,
    );
    assert!(
        result.passes > 1 && result.fragments.len() > 1,
        "{result:?}"
    );
    assert!(f64::from(result.spent) <= f64::from(blow.energy) + blow.kept * blow.strain);
}

/// A STOP THAT ENDS BELOW ITS CHUNKS' OWN STARTS AGAIN FROM THEIRS: what a landing hands the joints
/// is never less than nothing, and its assertion relies on it. A mutant that keeps the first stop
/// stops the server where a squeeze leaves none. Fixture: a member on its two ends, its first stop
/// found nothing.
#[test]
fn a_stop_below_its_chunks_own_starts_from_theirs() {
    let (breakage, chunks) = member();
    let speed = 3.0;
    let last = chunks.len() - 1;
    let points = [0, last].map(|k| under(chunks[k], centre(&breakage, chunks[k]), speed, 1.0));
    let landing = landing_of(&reading(points.to_vec(), DT), entity(GROUP));
    let strikes = landing.strikes(masses(&breakage, &chunks), &[0, last]);
    let (whole, apart) = strikes.whole(&landing.shared());
    let nothing = Stop {
        impulses: vec![0.0; 2],
        shares: vec![0.0; 2],
        ..Stop::default()
    };
    let all = [(0..chunks.len()).collect::<Vec<_>>()];
    let again = strikes.bettered(&all, nothing, &apart);
    assert!(apart.energy > 0.0 && again.energy >= apart.energy);
    assert!((again.energy - whole.energy).abs() <= 1e-3 * whole.energy);
}

/// WHAT THE JOINTS STORE, THE GROUND DID NOT TAKE: struck through soft ground, a member's cracks may
/// absorb what its joints store beside its contact's share of the stop, and never more than the
/// stop took. Two moving groups that both have joints share the one stop's strain as they share its
/// energy. A mutant that charges the ground's share on the strain leaves a board that passes its
/// strength whole; one that gives each group the whole strain spends it twice.
#[test]
fn the_ground_takes_no_part_of_what_the_joints_store() {
    let member = member();
    let (breakage, chunks) = &member;
    let speed = 3.0;
    let middle = chunks[chunks.len() / 2];
    let mass: f32 = chunks.iter().map(|&c| breakage.occupied_mass(c).mass).sum();
    let point = under(middle, centre(breakage, middle), speed, mass * speed);
    let hit = |jointed: bool| {
        let face = Contactor::ground();
        strike_met(&member, &[point], BodyAtStep::STILL, Met { face, jointed })
    };
    let share = f64::from(share(
        Contactor::chunk(&breakage.live.structure, middle),
        Contactor::ground(),
    ));
    let (alone, paired) = (hit(false), hit(true));
    let stop = f64::from(alone.energy) / share;
    assert!((alone.kept - (1.0 - share)).abs() <= 1e-6);
    let most = f64::from(alone.energy) + alone.kept * alone.strain;
    assert!(most > alone.strain && most <= stop * (1.0 + 1e-6));
    assert_eq!(paired.kept, 0.0);
    assert!((paired.strain - share * alone.strain).abs() <= 1e-6 * alone.strain);
    assert_eq!(paired.energy, alone.energy);
}

/// LENGTHS THAT STRIKE ONE LIGHT BODY SHARE ITS ONE STOP: a member falling across a body far
/// lighter than a length hands its joints no less than nothing. A mutant that stops each struck
/// length against that body alone counts its one momentum once a length, and takes more than the
/// whole landing had. Fixture: the member's two end lengths on a body of a hundredth of one's
/// mass, a metre's radius of gyration.
#[test]
fn struck_lengths_share_the_body_they_strike() {
    let member = member();
    let (breakage, chunks) = &member;
    let speed = 3.0;
    let light = 0.01 * breakage.occupied_mass(chunks[0]).mass;
    let centre = |c: usize| centre(breakage, c);
    let ends = [chunks[0], chunks[chunks.len() - 1]];
    let body = BodyAtStep {
        position: (centre(ends[0]) + centre(ends[1])) / 2.0,
        inverse_mass: Vec3::splat(1.0 / light),
        inverse_inertia: Mat3::from_diagonal(Vec3::splat(1.0 / light)),
        ..BodyAtStep::STILL
    };
    let points = ends.map(|c| under(c, centre(c), speed, light * speed / 2.0));
    let blow = strike(&member, &points, body);
    let energy = f64::from(0.5 * light * speed * speed);
    assert!(
        (0.0..0.1 * energy).contains(&blow.strain),
        "the light body takes the stop: {} J of {energy} J reach the joints",
        blow.strain
    );
}

/// A chunk of `structure` whose compliance differs from chunk `c`'s.
fn unlike(structure: &Structure, c: usize) -> usize {
    let own = Contactor::chunk(structure, c).compliance;
    (0..structure.chunks.len())
        .find(|&d| Contactor::chunk(structure, d).compliance != own)
        .expect("the house holds chunks of more than one material")
}

/// A chunk's share of a patch's energy against `against`, `c / (c + c_other)` ([`Blow::energy`]).
fn share(own: Contactor, against: Contactor) -> f32 {
    (own.compliance / (own.compliance + against.compliance)) as f32
}

/// ONE COLLISION, ONE BUDGET: two moving groups closing on each other each read the collision
/// from their own side, with its one effective mass `μ` and closing speed `v`; each may spend its
/// own compliance's share of the energy it dissipated, `½ μ v²`, and the two shares sum to it. A
/// mutant giving each side the whole spends it twice; one giving each the other's share spends it
/// once, each side the wrong part. Fixture: two lone chunks of unequal compliance, their centres
/// 1 m apart along the blow, closing at 3 m/s.
#[test]
fn two_groups_colliding_spend_one_collisions_energy() {
    let part = released_part();
    let (c, d) = (part.group[0], unlike(&part.structure, part.group[0]));
    let speed = 3.0;
    let (a, b) = (entity(GROUP), entity(GROUND));
    // Each body stands with its mass centred at `centre`, turned as built.
    let body = |chunk: usize, centre: Vec3| {
        let matter = part.breakage.occupied_mass(chunk);
        BodyAtStep {
            position: centre - matter.center_of_mass,
            com: matter.center_of_mass,
            inverse_mass: Vec3::splat(1.0 / matter.mass),
            inverse_inertia: matter.angular_inertia_tensor().inverse().to_mat3(),
            ..BodyAtStep::STILL
        }
    };
    let (at_c, at_d) = (body(c, Vec3::ZERO), body(d, Vec3::X));
    let [m, n] = [c, d].map(|chunk| part.breakage.occupied_mass(chunk).mass);
    let mass = m * n / (m + n);
    let side = |structure, own, body, theirs, normal: Vec3| ContactTransfer {
        reference: structure,
        reference_collider: own,
        other: body,
        other_collider: theirs,
        point: Vec3::X * 0.5,
        normal,
        impulse: normal * mass * speed,
        effective_mass: mass,
        gap: 0.0,
        closing_speed: speed,
        friction: 0.0,
    };
    let transfers = ContactTransfers::struck(
        vec![
            (
                vec![side(a, collider(c), b, collider(d), Vec3::X)],
                [at_c, at_d],
            ),
            (
                vec![side(b, collider(d), a, collider(c), Vec3::NEG_X)],
                [at_d, at_c],
            ),
        ],
        DT,
    );
    let spent = |body: Entity, own: usize, theirs: usize| {
        let against = Contactor::chunk(&part.structure, theirs);
        let (blow, _) = landing_of(&transfers, body).blow(
            &part.structure,
            (&[own], part.structure.chunks[own].centroid),
            DT,
            |c| part.breakage.occupied_mass(c),
            |_| own,
            |_| bare(against),
        );
        (
            blow.energy,
            share(Contactor::chunk(&part.structure, own), against),
        )
    };
    let dissipated = 0.5 * mass * speed * speed;
    let sides = [spent(a, c, d), spent(b, d, c)];
    for (energy, share) in sides {
        assert!((energy - dissipated * share).abs() <= 1e-3 * dissipated);
    }
    let total: f32 = sides.iter().map(|side| side.0).sum();
    assert!((total - dissipated).abs() <= 1e-3 * dissipated);
}

/// A GROUP SPENDS ITS COMPLIANCE SHARE AGAINST ANY SIDE: a patch's `½ J v` leaves the group its
/// struck chunk's [`share`] against the side it meets, each side [`meets`] names read from its
/// owner; a rigid side's zero compliance leaves it the whole. The landing's crack budget relies
/// on it: a mutant reading a side by the wrong owner (the ground as rigid, an element as the
/// ground) fails that side's row; one giving the whole against a side that is no moving group, or
/// the other side's share, spends the wrong part; one taking one chunk's compliance for a whole
/// landing misprices the unlike patch. Fixture: the part's first chunk, alone, struck under its
/// centre at 3 m/s, an element and a moving chunk of the house's two materials apart; then that
/// chunk and one of the other material as one group, each struck under its own centre.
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
    let speed = 3.0;
    let matter = |c: usize| part.breakage.occupied_mass(c);
    // What the chunk's own stop takes, J.
    let taken = |c: usize| 0.5 * matter(c).mass * speed * speed;
    let whole = taken(c);
    let under = |c: usize| {
        let mut point = part.point(0, speed, matter(c).mass * speed);
        point.reference_collider = collider(c);
        point.point = part.structure.chunks[c].centroid + matter(c).center_of_mass;
        point
    };
    let spent = |struck: &[usize], against: Contactor| {
        let points = struck.iter().map(|&c| under(c)).collect();
        part.read_on(&reading(points, DT), struck, against).energy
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
        let (energy, expected) = (spent(&[c], against), whole * share(own, against));
        assert!(
            (energy - expected).abs() <= 1e-3 * whole,
            "{name}: spent {energy} J of {whole} J, its share {expected} J"
        );
    }
    let ground = Contactor::ground();
    let energy = spent(&[c.min(d), c.max(d)], ground);
    let expected = taken(c) * share(own, ground) + taken(d) * share(theirs, ground);
    assert!(
        (energy - expected).abs() <= 1e-3 * expected,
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
    let stiff = part.landing_on(speed, Contactor::RIGID);
    let yielding = part.landing_on(speed, ground);
    let peak = |blow: &Blow| blow.knocks[0].force.length();
    assert!((peak(&yielding) / peak(&stiff) - ratio as f32).abs() < 1e-3);
    assert!(!part.crumble(&stiff).cracked.is_empty());
    assert!(part.crumble(&yielding).cracked.is_empty());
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
    let blow = part.landing(4.0 * part.threshold(Contactor::ground()));
    let mut failures = part.failures(&blow);
    failures.sort_by(|a, b| {
        overload(b)
            .total_cmp(&overload(a))
            .then(a.joint.cmp(&b.joint))
    });
    let total: f32 = failures.iter().map(price).sum();
    assert!(total > 0.0, "the field cracks bonds");
    for share in [0.0, 0.25, 0.5, 1.0, 2.0] {
        let energy = total * share;
        // The strain's own part of the energy is `the_ground_takes_no_part_of_what_the_joints_store`.
        let result = part.crumble(&Blow {
            energy,
            kept: 0.0,
            ..blow.clone()
        });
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
