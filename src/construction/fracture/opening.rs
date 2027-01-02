//! What a push on one face of a wall throws out of its back, about the game's environment
//! destruction (game state only): one law for a round's nose ([`by_nose`]) and for a burst at the
//! face ([`by_burst`]).
//!
//! - **The push reaches the back.** A force `F` at depth `h` under the back face loads a point of it
//!   `r` off its axis with `F h / 2π(h² + r²)^1.5`. Matter there is loose where that beats its
//!   dynamic pull ([`Loosening::strength`]), and no farther out than the push's own wave has run
//!   ([`Loosening::wave`]): a cause never outruns its wave.
//! - **The wall keeps what its rim holds.** Of the push since the first matter let go, the wall gets
//!   no more than the pull over the opening's slant. What is loose takes the rest, shared as the
//!   push reached it, and none of it outruns the nose.
//! - **Units leave whole.** Matter laid of units ([`Material::units`]) comes at least a unit wide and
//!   a unit deep, its push shared over all its mass, and slides out between two beds that the weight
//!   above presses: over a depth `D` it leaves at `v² ≥ 2(μ s D + 2 G_II) / (ρ h)`, `s` the pressure
//!   on the beds, `h` a course, `G_II` the seam's shear fracture energy. DERIVED: the sliding work
//!   `μ s D² w` of two beds whose contact shrinks as the unit leaves, and `2 G_II D w`, against
//!   `½ ρ D h w v²`. Matter of no units has no beds: what leaves it carries at least the energy that
//!   parts its rim ([`Wall::parting`]).
//! - **Shape** (ASSUMED): from the front radius it widens at 45° to the back, flatter where the wall
//!   is too thin for that ([`flare`]).
//!
//! SIMPLIFIED: units that leave together do not rub on each other, so each pays for its own beds
//! alone; wood parts at its seam's energy every way, the fibres its rim cuts included; the wall is as
//! wide as its push, so an edge near by changes what an opening takes, not its radii.

use std::f32::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

use super::{Loosening, Material};

/// Resolution: the steps a nose's way is read in, and the rings matter without units is. DERIVED: a
/// 25 cm wall in 4 mm steps and a blowout of 15 cm in rings of 3 mm, finer than a player sees.
const STEPS: usize = 64;
const RINGS: usize = 48;

/// Resolution: the bins a burst's arrivals are gathered in, a wall's thickness of distance from the
/// axis or, farther out, an e-fold of it: what reaches the back varies over no less.
const BINS: f32 = 16.0;

/// The wall a push meets.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wall<'a> {
    pub material: &'a Material,
    /// From the pushed face to the free back, normal to the back, m.
    pub thickness: f32,
    /// The pressure on its beds at rest, Pa, 0 or more.
    pub bedded: f32,
}

/// A stretch of a nose's way through a wall, at the mean force `energy / length` and the mean speed
/// `energy / momentum`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stroke {
    /// m.
    pub length: f32,
    /// What the nose spent over it, J.
    pub energy: f32,
    /// What the nose lost over it, N·s.
    pub momentum: f32,
}

/// One push of a burst on the wall's face.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Arrival {
    /// Its distance from the opening's axis, m.
    pub off: f32,
    /// How deep under the wall's face it lands, m: on the floor of an earlier pit.
    pub under: f32,
    /// Its impulse into the wall, N·s.
    pub push: f32,
    /// When it lands, s, and how long it lasts from then, s.
    pub at: f32,
    pub lasts: f32,
}

/// What a push opened: its radii on the pushed face and on the back, m, and the mean speed of what
/// left, m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Opening {
    pub front: f32,
    pub back: f32,
    pub speed: f32,
}

/// How far before the back an opening of these radii begins to widen, in a wall it crosses over
/// `along` m.
pub(crate) fn flare(front: f32, back: f32, along: f32) -> f32 {
    (back - front).clamp(0.0, along)
}

/// Matter about an opening's axis that leaves together or stays.
#[derive(Clone, Copy, Debug)]
struct Ring {
    inner: f32,
    outer: f32,
    /// The radius that halves it.
    middle: f32,
    /// m².
    area: f32,
}

impl Wall<'_> {
    /// The rings from `inner` out to at least `to`: a unit's face each, or even steps in matter of none.
    fn rings(&self, inner: f32, to: f32) -> impl Iterator<Item = Ring> {
        let step = (to - inner) / RINGS as f32;
        let face = self.material.units.map(|units| {
            ((units.unit[0] + units.joint) * (units.unit[1] + units.joint)) as f32 / PI
        });
        let rim = move |n: usize| match face {
            Some(face) => (inner * inner + n as f32 * face).sqrt(),
            None => inner + n as f32 * step,
        };
        (0..)
            .map(move |n| {
                let (inner, outer) = (rim(n), rim(n + 1));
                Ring {
                    inner,
                    outer,
                    middle: inner.hypot(outer) * FRAC_1_SQRT_2,
                    area: PI * (outer * outer - inner * inner),
                }
            })
            .take_while(move |ring| ring.inner < to)
    }

    /// The least depth matter leaves it in.
    fn shallowest(&self) -> f32 {
        let unit = (self.material.units).map_or(0.0, |units| units.unit[2] as f32);
        unit.min(self.thickness)
    }

    /// How deep the matter `r` off the axis of an opening of these radii leaves.
    fn depth(&self, front: f32, back: f32, r: f32) -> f32 {
        if r <= front {
            return self.thickness;
        }
        let cone = flare(front, back, self.thickness) * (back - r) / (back - front);
        cone.max(self.shallowest())
    }

    /// The least speed matter `depth` m deep leaves its beds at.
    fn held(&self, depth: f32) -> f32 {
        self.material.units.map_or(0.0, |units| {
            let course = (units.unit[1] + units.joint) as f32;
            let rubbing = self.material.friction * self.bedded * depth;
            let opening = 2.0 * self.material.seam.shear.energy;
            (2.0 * (rubbing + opening) / (self.material.density * course)).sqrt()
        })
    }

    /// The energy that parts matter of no units round an opening of these radii, J: its rim, through the
    /// wall, at the seam's own fracture energy. Units pay theirs at their beds ([`Self::held`]).
    fn parting(&self, front: f32, back: f32) -> f32 {
        if self.material.units.is_some() {
            return 0.0;
        }
        let widens = flare(front, back, self.thickness);
        let rim = PI * (front + back) * widens.hypot(back - front)
            + 2.0 * PI * front * (self.thickness - widens);
        self.material.seam.fracture_energy * rim
    }

    /// The widest opening whose outermost matter still beats its beds, and whose whole matter its rim.
    /// `loose` is each ring that let go with the push that reached it since, N·s, from the axis out
    /// without a gap; the front radius is `front`, or the back's where that is less; `given` the push
    /// what leaves must take, by the opening's radii; `nose` the fastest it may go.
    fn widest(
        &self,
        loose: &[(Ring, f32)],
        front: f32,
        nose: f32,
        given: impl Fn(f32, f32) -> f32,
    ) -> Option<Opening> {
        (1..=loose.len()).rev().find_map(|n| {
            let taken = &loose[..n];
            let back = taken[n - 1].0.outer;
            let front = front.min(back);
            let reached: f32 = taken.iter().map(|(_, push)| push).sum();
            let more = (given(front, back) / reached).max(1.0);
            let (mut mass, mut momentum, mut energy, mut edge) = (0.0, 0.0, 0.0, (0.0, 0.0));
            for &(ring, push) in taken {
                let depth = self.depth(front, back, ring.middle);
                let weight = self.material.density * ring.area * depth;
                let speed = (push * more / weight).min(nose);
                mass += weight;
                momentum += weight * speed;
                energy += weight * speed * speed / 2.0;
                edge = (speed, depth);
            }
            let leaves =
                edge.0 > 0.0 && edge.0 >= self.held(edge.1) && energy >= self.parting(front, back);
            leaves.then(|| Opening {
                front,
                back,
                speed: momentum / mass,
            })
        })
    }
}

/// What a nose throws out of `wall`'s back along `way`, its stretches in order from the pushed face,
/// which it crosses at a cosine `cos` to the back's normal, in a channel of radius `channel` m;
/// `None` where no matter leaves.
pub(crate) fn by_nose(wall: &Wall, way: &[Stroke], cos: f32, channel: f32) -> Option<Opening> {
    /// One step: the force toward the back, N, how deep under the back, m, how long, s, and when it
    /// ends.
    struct Step {
        force: f32,
        under: f32,
        lasts: f32,
        ends: f32,
    }
    let Loosening { wave, strength } = wall.material.loosening;
    let whole: f32 = way.iter().map(|stroke| stroke.length).sum();
    let (mut steps, mut gone, mut ends, mut nose) = (Vec::new(), 0.0, 0.0, 0.0_f32);
    for stroke in way {
        let n = (STEPS as f32 * stroke.length / whole).ceil() as usize;
        let speed = stroke.energy / stroke.momentum;
        let long = stroke.length / n as f32;
        nose = nose.max(speed);
        for _ in 0..n {
            let under = wall.thickness - (gone + long / 2.0) * cos;
            gone += long;
            ends += long / speed;
            if under > 0.0 {
                steps.push(Step {
                    force: stroke.energy / stroke.length * cos,
                    under,
                    lasts: long / speed,
                    ends,
                });
            }
        }
    }
    let most = steps.iter().map(|step| step.force).fold(0.0, f32::max);
    // DERIVED: `F h / 2π(h² + r²)^1.5 = σ` is widest at `r² = 2 k / 3√3`, `k = F / 2πσ`, whatever `h`.
    let reach = (most / (2.0 * PI * strength) * 2.0 / 27.0_f32.sqrt()).sqrt();
    let mut first = steps.len();
    let mut loose = Vec::new();
    for ring in wall.rings(channel, channel + reach) {
        let (mut push, mut let_go) = (0.0, None);
        for (k, step) in steps.iter().enumerate() {
            let force = step.force
                * step.under
                * (step.under.hypot(ring.inner).recip() - step.under.hypot(ring.outer).recip());
            if let_go.is_none()
                && force >= strength * ring.area
                && step.under.hypot(ring.middle) <= channel + wave * step.ends
            {
                let_go = Some(k);
            }
            if let_go.is_some() {
                push += force * step.lasts;
            }
        }
        let Some(k) = let_go else { break };
        first = first.min(k);
        loose.push((ring, push));
    }
    let since = &steps[first..];
    let push: f32 = since.iter().map(|step| step.force * step.lasts).sum();
    let lasted: f32 = since.iter().map(|step| step.lasts).sum();
    wall.widest(&loose, channel, nose, |front, back| {
        push - strength * PI * (back * back - front * front) * lasted
    })
}

/// Arrivals at one distance from the axis, gathered: their push, its mean place and its first two
/// moments in time.
#[derive(Clone, Copy, Debug, Default)]
struct Bin {
    off: f32,
    under: f32,
    push: f32,
    at: f64,
    spread: f64,
}

/// What a burst's `arrivals` on `wall`'s face throw out of its back, clean through within the pushed
/// disc: the even disc whose half the push falls in the same circle as half of this one; `None`
/// where no matter leaves.
///
/// The stress at the back is a triangular pulse of the push that reaches it there and of that
/// push's own spread in time.
pub(crate) fn by_burst(wall: &Wall, arrivals: &[Arrival]) -> Option<Opening> {
    let Loosening { wave, strength } = wall.material.loosening;
    let thickness = wall.thickness;
    let mut bins: Vec<Bin> = Vec::new();
    for arrival in arrivals {
        let k = (BINS * (arrival.off / thickness).asinh()) as usize;
        if bins.len() <= k {
            bins.resize(k + 1, Bin::default());
        }
        let bin = &mut bins[k];
        let (push, lasts) = (f64::from(arrival.push), f64::from(arrival.lasts));
        let middle = f64::from(arrival.at) + lasts / 2.0;
        bin.off += arrival.push * arrival.off;
        bin.under += arrival.push * arrival.under;
        bin.push += arrival.push;
        bin.at += push * middle;
        // DERIVED: a triangular pulse's variance is its base squared over 24.
        bin.spread += push * (middle * middle + lasts * lasts / 24.0);
    }
    bins.retain(|bin| bin.push > 0.0);
    for bin in &mut bins {
        bin.off /= bin.push;
        bin.under /= bin.push;
    }
    let whole: f32 = bins.iter().map(|bin| bin.push).sum();
    let under = bins.iter().map(|bin| bin.push * bin.under).sum::<f32>() / whole;
    let mut within = 0.0;
    let half = bins.iter().find(|bin| {
        within += bin.push;
        within >= whole / 2.0
    })?;
    let disc = SQRT_2 * half.off;
    // The push on a square metre of the back `r` off the axis, Pa·s, and how long it lasts there, s.
    let reached = |r: f32| {
        let (mut push, mut at, mut spread) = (0.0_f64, 0.0, 0.0);
        for bin in &bins {
            let through = thickness - bin.under;
            // The mean over the circle the bin's arrivals lie on, by its two-point Gauss rule.
            for cos in [FRAC_1_SQRT_2, -FRAC_1_SQRT_2] {
                let far = (through * through + r * r + bin.off * bin.off - 2.0 * r * bin.off * cos)
                    .sqrt();
                let share = f64::from(through / (4.0 * PI * far.powi(3)));
                let late = f64::from(far / wave);
                push += share * f64::from(bin.push);
                at += share * (bin.at + late * f64::from(bin.push));
                spread +=
                    share * (bin.spread + 2.0 * late * bin.at + late * late * f64::from(bin.push));
            }
        }
        let middle = at / push;
        let lasts = (24.0 * (spread / push - middle * middle).max(0.0)).sqrt();
        (push as f32, lasts as f32)
    };
    let (_, lasted) = reached(0.0);
    let ran = disc + wave * lasted;
    // The whole push frees no more than it could take out of its beds at the least depth.
    let least = wall.shallowest();
    let freed = (whole / (PI * wall.material.density * least * wall.held(least))).sqrt();
    let loose: Vec<(Ring, f32)> = (wall.rings(0.0, ran.min(freed)))
        .map_while(|ring| {
            let (push, lasts) = reached(ring.middle);
            (2.0 * push >= strength * lasts && ring.middle.hypot(thickness - under) <= ran)
                .then_some((ring, push * ring.area))
        })
        .collect();
    wall.widest(&loose, disc, f32::INFINITY, |front, back| {
        let landed: f32 = (bins.iter().filter(|bin| bin.off <= front))
            .map(|bin| bin.push)
            .sum();
        landed - strength * PI * (back * back - front * front) * lasted
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construction::schema::SurfaceFrame;

    /// Fixture: one brick thick, m.
    const WALL: f32 = 0.25;
    /// Fixture: what presses the beds of a one-storey wall at a man's height, Pa.
    const STOREY: f32 = 20e3;

    fn brick() -> Material {
        Material::shipped("Brick", SurfaceFrame::Upright)
    }

    fn wood() -> Material {
        Material::shipped("Wood", SurfaceFrame::Grain([0.0, 1.0, 0.0]))
    }

    fn wall(material: &Material, thickness: f32, bedded: f32) -> Wall<'_> {
        Wall {
            material,
            thickness,
            bedded,
        }
    }

    /// Fixture: a nose of `mass` kg at `speed` m/s crossing `wall` square on in a channel of `radius`
    /// m, at the force that crushes one.
    fn shot(wall: &Wall, mass: f32, speed: f32, radius: f32) -> [Stroke; 1] {
        let energy = wall.material.crush * PI * radius * radius * wall.thickness;
        let left = (speed * speed - 2.0 * energy / mass).sqrt();
        [Stroke {
            length: wall.thickness,
            energy,
            momentum: mass * (speed - left),
        }]
    }

    /// Fixture: a casing of `push` N·s thrown at 800 m/s from a point `off` m before the wall, in a ring
    /// from 35° to 55° about the axis.
    fn casing(push: f32, off: f32) -> Vec<Arrival> {
        const RAYS: usize = 200;
        (0..RAYS)
            .map(|k| {
                let angle = (35.0 + 20.0 * (k as f32 + 0.5) / RAYS as f32).to_radians();
                Arrival {
                    off: off * angle.tan(),
                    under: 0.0,
                    push: push / RAYS as f32,
                    at: off / angle.cos() / 800.0,
                    lasts: 0.0,
                }
            })
            .collect()
    }

    /// What an opening's shape throws, kg: all of it, or what stood about the channel a nose crushed.
    fn thrown(wall: &Wall, opening: &Opening, crushed: bool) -> f32 {
        let Opening { front, back, .. } = *opening;
        let widens = flare(front, back, wall.thickness);
        let cone = PI / 3.0 * widens * (front * front + front * back + back * back);
        let bored = if crushed {
            -widens
        } else {
            wall.thickness - widens
        };
        wall.material.density * (cone + PI * front * front * bored)
    }

    /// The bed term: what presses a wall holds its units in it. A mutant without the term, or with
    /// the pressure helping a unit out, fails here.
    #[test]
    fn more_weight_above_never_widens_an_opening() {
        let brick = brick();
        let under = |bedded: f32| {
            let wall = wall(&brick, WALL, bedded);
            [
                by_nose(&wall, &shot(&wall, 10.0, 770.0, 0.05), 1.0, 0.05),
                by_burst(&wall, &casing(5000.0, 0.18)),
            ]
            .map(|opening| opening.map_or(0.0, |opening| opening.back))
        };
        let pressed = [0.0, 5e3, 15e3, 30e3, 60e3, 1e6, 1e9].map(under);
        for pair in pressed.windows(2) {
            for (lighter, heavier) in pair[0].iter().zip(pair[1]) {
                assert!(heavier <= *lighter, "{pressed:?}");
            }
        }
        for (light, heavy) in pressed[0].iter().zip(pressed[5]) {
            assert!(heavy > 0.0 && heavy < *light, "{pressed:?}");
        }
        assert_eq!(pressed[6], [0.0; 2], "nothing slides out from under that");
    }

    /// Only matter laid of units has beds: what presses wood changes nothing, and a shot opens it.
    #[test]
    fn matter_of_no_units_has_no_beds() {
        let wood = wood();
        let under = |bedded: f32| {
            let wall = wall(&wood, 0.22, bedded);
            by_nose(&wall, &shot(&wall, 10.0, 770.0, 0.04), 1.0, 0.04)
        };
        assert!(under(0.0).is_some());
        assert_eq!(under(0.0), under(1e6));
    }

    /// WHAT LEAVES MATTER OF NO UNITS PAYS FOR PARTING IT: a far burst that could only creep a stack of
    /// logs apart opens nothing in it, and a near one does. Mutant: matter without beds leaves for free.
    /// Fixture: a stack a metre thick, pushed evenly on a disc of a metre's radius.
    #[test]
    fn a_push_too_weak_to_part_loose_matter_opens_nothing() {
        const RAYS: usize = 200;
        let logs = Material::shipped("Cordwood", SurfaceFrame::Upright);
        let pushed = |push: f32, material: &Material| {
            let arrivals: Vec<Arrival> = (0..RAYS)
                .map(|k| Arrival {
                    off: ((k as f32 + 0.5) / RAYS as f32).sqrt(),
                    under: 0.0,
                    push: push / RAYS as f32,
                    at: 0.0,
                    lasts: 1e-3,
                })
                .collect();
            by_burst(&wall(material, 1.0, 0.0), &arrivals)
        };
        let mut unheld = logs;
        unheld.seam.fracture_energy = 0.0;
        let creeps = pushed(100.0, &unheld).expect("fixture: its strength alone does not hold it");
        assert!(creeps.speed < 0.2, "fixture: {creeps:?}");
        assert_eq!(pushed(100.0, &logs), None);
        assert!(pushed(1000.0, &logs).is_some());
    }

    #[test]
    fn without_a_push_nothing_leaves() {
        let (brick, wood) = (brick(), wood());
        for material in [&brick, &wood] {
            let wall = wall(material, WALL, 0.0);
            assert_eq!(by_nose(&wall, &[], 1.0, 0.05), None);
            assert_eq!(by_burst(&wall, &[]), None);
        }
    }

    /// The matter that leaves carries no more than the push that came, and never outruns the nose.
    #[test]
    fn what_leaves_takes_no_more_than_the_push_that_came() {
        let (brick, wood) = (brick(), wood());
        for material in [&brick, &wood] {
            for thickness in [0.03, 0.12, WALL, 0.51] {
                let wall = wall(material, thickness, 5e3);
                let way = shot(&wall, 10.0, 770.0, 0.04);
                if let Some(opening) = by_nose(&wall, &way, 1.0, 0.04) {
                    assert!(thrown(&wall, &opening, true) * opening.speed <= way[0].momentum);
                    assert!(opening.speed <= way[0].energy / way[0].momentum);
                }
                let arrivals = casing(5000.0, 0.18);
                if let Some(opening) = by_burst(&wall, &arrivals) {
                    assert!(
                        thrown(&wall, &opening, false) * opening.speed <= 5000.0,
                        "{opening:?}"
                    );
                }
            }
        }
    }

    /// Expectation (the owner's table of the believable, with absurd ends): through a house's one-brick
    /// wall a solid shot tears a hole 15 to 60 cm across and a casing bursting on it one of 0.7 to
    /// 1.7 m, at the speed of thrown brick; a machine gun's bullet drills, and frees no unit.
    #[test]
    fn an_opening_in_brick_lies_between_a_drilled_hole_and_a_lost_wall() {
        let brick = brick();
        let wall = wall(&brick, WALL, STOREY);
        let shot =
            |mass, speed, radius| by_nose(&wall, &shot(&wall, mass, speed, radius), 1.0, radius);
        let solid = shot(10.0, 770.0, 0.05).expect("a solid shot opens the back");
        assert!((0.15..0.6).contains(&(2.0 * solid.back)), "{solid:?}");
        assert!((3.0..25.0).contains(&solid.speed), "{solid:?}");
        let burst = by_burst(&wall, &casing(5000.0, 0.18)).expect("a burst opens the back");
        assert!((0.7..1.7).contains(&(2.0 * burst.back)), "{burst:?}");
        assert!((3.0..45.0).contains(&burst.speed), "{burst:?}");
        assert_eq!(shot(0.0115, 780.0, 0.0045), None);
    }
}
