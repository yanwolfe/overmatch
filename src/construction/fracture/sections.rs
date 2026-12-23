//! The sections inside one loose chunk, in the game's building-destruction model (game state
//! only): how far what meets the chunk asks of it past what its own matter carries. The design is
//! `.agents/scratch/press-strength-design-2026-12-23.md`; `debris::press` asks it.
//!
//! A section is a joint the bake did not cut. It carries what lies on one side of it (statics,
//! exact for a rigid body): the contacts there, less what keeps that side's matter in the chunk's
//! rigid motion, so a chunk that only falls is asked nothing. It holds what a seam of its plane and
//! area holds, by the joint law's own reading ([`Patch::reading`]).
//!
//! - **A contact is a patch**, read as its resultant where its push acts, never as its points.
//! - **The planes** stand across the chunk's three axes at each contact, through its resultant and
//!   at each end of its patch: between them the bending and the shear have no peak (DERIVED, beam
//!   statics; the chunk's own matter bends between them). Each is read a hair to either side, so a
//!   contact on the plane itself lies past it once and once not.
//! - **Tension** is what bending the compression across the plane cannot hold: brickwork parts
//!   where its thrust leaves it, not where a rim opens ([`Patch::past_thrust`]).
//! - **Shear** is the least that any spread of the patches the plane runs through leaves on it
//!   ([`Contact::share`], [`least_shear`]): a contact is known by its resultant, not by how its push
//!   spreads. All the compression across the plane grips it.
//!
//! So a press above its own rest asks for no more however hard it presses, wherever on the chunk it
//! stands, and a chunk between two such asks what its own weight asks.
//!
//! **StandIns**, each for what the game does not have:
//! - a chunk's section across an axis is the one through its centre of mass, wherever the plane
//!   stands. Near an end the true cut may be smaller, and what would part there is a chip, whose law
//!   is bearing at a point; at the foot of a chunk that flares it is larger, and a thrust standing
//!   there past the middle's rim reads as bending the true cut would hold;
//! - two flat rests read as two points, so a press between them bends the chunk over their centres'
//!   span, not the clear one.

use bevy::math::{DMat3, DQuat, DVec3};

use super::bondsolve::{Motion, Node, Patch, Wrench, polygon};
use super::{Block, Material, Plane};
use crate::substances::UnitFormat;

/// One point a contact meets a chunk at, in the construction frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Point {
    /// m.
    pub at: DVec3,
    /// Unit, out of the chunk.
    pub out: DVec3,
    /// On the chunk, N, friction with it.
    pub force: DVec3,
}

/// One patch of contact on a chunk, in the construction frame.
#[derive(Clone, Debug)]
pub(crate) struct Contact {
    /// Where its push acts, m.
    at: DVec3,
    /// What it puts on the chunk there, N and N m.
    on: Wrench,
    /// All its points, m, those that pushed nothing with them: how far it reaches.
    points: Vec<DVec3>,
    /// Its points' forces, summed without direction, N.
    size: f64,
}

impl Contact {
    /// The patch of `points`; none where none pushes.
    pub(crate) fn of(points: &[Point]) -> Option<Self> {
        let push = |point: &Point| (-point.force.dot(point.out)).max(0.0);
        let pushed: f64 = points.iter().map(push).sum();
        if pushed <= 0.0 {
            return None;
        }
        let at = points.iter().map(|p| p.at * push(p)).sum::<DVec3>() / pushed;
        let mut on = Wrench::default();
        for point in points {
            on.add(Wrench::at(point.force, point.at - at), 1.0);
        }
        Some(Self {
            at,
            on,
            points: points.iter().map(|p| p.at).collect(),
            size: points.iter().map(|p| p.force.length()).sum(),
        })
    }

    /// Where its points begin and end along unit `axis`, m from the frame's origin.
    fn reach(&self, axis: DVec3) -> (f64, f64) {
        (self.points.iter())
            .map(|p| p.dot(axis))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(near, far), x| {
                (near.min(x), far.max(x))
            })
    }

    /// The least and the most share of it that can lie past the plane at `stands` along unit
    /// `toward`, its resultant where it is: all or nothing where the plane does not run through its
    /// points. DERIVED, statics, with its resultant `d` past the plane: the least is `d / far` at
    /// its farthest point, the rest on the plane; before the plane the same holds of what does not
    /// lie past it.
    fn share(&self, stands: f64, toward: DVec3) -> (f64, f64) {
        let d = self.at.dot(toward) - stands;
        let (near, far) = self.reach(toward);
        let (near, far) = (near - stands, far - stands);
        if near < 0.0 && far > 0.0 {
            ((d / far).max(0.0), (1.0 - d / near).min(1.0))
        } else {
            let past = if d > 0.0 { 1.0 } else { 0.0 };
            (past, past)
        }
    }
}

/// Resolution: how often [`least_shear`] goes through the patches. MEASURED on random chunks under
/// two to four patches: one pass asks for up to 0.7 % over the least, two for under 0.01 %.
const SPREADS: usize = 2;

/// The shear across a section of `patch` about unit `normal` under `carried` and those shares of
/// `patches` (each a wrench, its least and its most share) that leave the least of it: the least
/// mean square, `(|f|² + t² / polar) / area²` for a force `f` in the plane and a twist `t` about
/// `normal` (DERIVED, [`Patch::traction`]'s field over the section).
fn least_shear(
    patch: &Patch,
    normal: DVec3,
    mut carried: Wrench,
    patches: &[(Wrench, f64, f64)],
) -> Wrench {
    let mut shares: Vec<f64> = (patches.iter())
        .map(|(_, least, most)| (least + most) / 2.0)
        .collect();
    for ((on, ..), &share) in patches.iter().zip(&shares) {
        carried.add(*on, share);
    }
    let dot = |a: Wrench, b: Wrench| {
        let twist = |w: Wrench| w.angular.dot(normal);
        a.linear.reject_from_normalized(normal).dot(b.linear) + twist(a) * twist(b) / patch.polar
    };
    for _ in 0..SPREADS {
        for ((on, least, most), share) in patches.iter().zip(&mut shares) {
            let own = dot(*on, *on);
            if own <= 0.0 {
                continue; // It only presses the plane.
            }
            let next = (*share - dot(carried, *on) / own).clamp(*least, *most);
            carried.add(*on, next - *share);
            *share = next;
        }
    }
    carried
}

/// A chunk's matter and its three sections, kept from load.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sections {
    /// m³.
    volume: f64,
    /// Its centre of mass in the construction frame, m, and how far its corners reach from it.
    centre: DVec3,
    radius: f64,
    /// Its inertia about its centre of mass per unit density, m⁵.
    tensor: DMat3,
    cuts: [Cut; 3],
}

/// The section across one of a chunk's axes.
#[derive(Clone, Debug, PartialEq)]
struct Cut {
    normal: DVec3,
    /// m².
    area: f64,
    patch: Patch,
    /// The longest lever a load on the chunk has about the section's centre, on whichever plane
    /// across the axis, m.
    lever: f64,
}

impl Cut {
    fn of(block: &Block, centre: DVec3, normal: DVec3) -> Self {
        let face = block.cross_section(centre.as_vec3(), normal.as_vec3());
        assert!(
            face.len() >= 3,
            "a plane through a solid's centre of mass crosses it: {block:?} across {normal}"
        );
        let (area, middle) = polygon(&face, normal);
        let patch = Patch::moments(&face, normal, area, middle)
            .expect("a section through the middle of a law block, a solid, is no sliver");
        let from = || block.points.iter().map(|p| p.as_dvec3() - middle);
        let along = || from().map(|r| r.dot(normal));
        let length =
            along().fold(f64::NEG_INFINITY, f64::max) - along().fold(f64::INFINITY, f64::min);
        let aside = from().map(|r| r.reject_from_normalized(normal).length());
        Self {
            normal,
            area,
            patch,
            lever: length.hypot(aside.fold(0.0, f64::max)),
        }
    }
}

impl Sections {
    /// The sections of `block` across the axes of `frame`, its principal ones.
    pub(crate) fn of(block: &Block, frame: DQuat) -> Self {
        let about = block.center().as_dvec3();
        let whole = block.matter(about);
        let centre = about + whole.centroid();
        Self {
            volume: whole.volume,
            centre,
            radius: (block.points.iter())
                .map(|p| p.as_dvec3().distance(centre))
                .fold(0.0, f64::max),
            tensor: whole.tensor(),
            cuts: [DVec3::X, DVec3::Y, DVec3::Z]
                .map(|axis| Cut::of(block, centre, (frame * axis).normalize())),
        }
    }

    /// The work that opens every unit face in the chunk, J: all that holds its matter together.
    /// It leaves out the friction of units sliding apart, for which the game has no law.
    pub(crate) fn work(&self, material: &Material, units: UnitFormat) -> f64 {
        self.volume * units.faces() * f64::from(material.seam.fracture_energy)
    }

    /// Its rigid motion under `contacts` alone, turning at `spin` (construction frame): its weight
    /// moves every part of it alike and bends none.
    fn motion(&self, density: f64, spin: DVec3, contacts: &[Contact]) -> Motion {
        let node = Node {
            centre: self.centre,
            fixed: false,
        };
        Motion::of(
            &[node],
            &[density * self.volume],
            &[self.tensor * density],
            spin,
            &[total(contacts, self.centre)],
        )
    }

    /// Whether `contacts` cannot ask a section for more than it holds, whichever planes they
    /// stand on: [`Self::overload`] is then at most 1. DERIVED: what crosses a plane balances what
    /// lies on either side of it, so in tension it is at most half of all that acts on the chunk,
    /// its matter's inertia with it, at the longest lever; the shear reading may take a share of a
    /// patch without what balances it, so it is bounded by the whole.
    pub(crate) fn hold(&self, material: &Material, spin: DVec3, contacts: &[Contact]) -> bool {
        let density = f64::from(material.density);
        let inertia =
            density * self.volume * (self.motion(density, spin, contacts)).most_within(self.radius);
        let all = inertia + contacts.iter().map(|contact| contact.size).sum::<f64>();
        let [tensile, bending, cohesion] = [
            material.seam.tensile,
            material.seam.bending,
            material.seam.shear.cohesion,
        ]
        .map(f64::from);
        self.cuts.iter().all(|cut| {
            let per_area = all / cut.area;
            let (pull, bent) = (
                per_area / 2.0,
                per_area / 2.0 * cut.lever * cut.patch.weakest(cut.normal),
            );
            let twisted = per_area * cut.lever * cut.patch.radius() / cut.patch.polar;
            pull + tensile / bending * bent <= tensile && per_area + twisted <= cohesion
        })
    }

    /// Demand over capacity of the chunk's most overloaded section, `block` its shape, under
    /// `contacts` in one physics step, turning at `spin` (construction frame); zero where they ask
    /// nothing of any.
    pub(crate) fn overload(
        &self,
        block: &Block,
        material: &Material,
        spin: DVec3,
        contacts: &[Contact],
    ) -> f64 {
        let density = f64::from(material.density);
        let motion = self.motion(density, spin, contacts);
        let friction = f64::from(material.friction);
        let mut most = 0.0_f64;
        for cut in &self.cuts {
            let normal = cut.normal;
            let mut planes: Vec<f64> = (contacts.iter())
                .flat_map(|contact| {
                    let (near, far) = contact.reach(normal);
                    [near, contact.at.dot(normal), far]
                })
                .collect();
            planes.sort_unstable_by(f64::total_cmp);
            planes.dedup();
            for stands in planes {
                let centre = cut.patch.centre + normal * (stands - cut.patch.centre.dot(normal));
                let past = block.past(centre, normal);
                if past.volume <= 0.0 || past.volume >= self.volume {
                    continue; // At the chunk's end or clear of it, the plane parts nothing.
                }
                let middle = past.centroid();
                // What keeps each side in the motion: together, all the contacts put on the chunk.
                let kept = motion
                    .keeping(
                        density * past.volume,
                        centre + middle,
                        past.tensor() * density,
                    )
                    .about(middle);
                let mut rest = total(contacts, centre);
                rest.add(kept, -1.0);
                for (toward, stands, kept) in [(normal, stands, kept), (-normal, -stands, rest)] {
                    let mut bent = Wrench::default();
                    bent.add(kept, -1.0);
                    let (mut whole, mut spread) = (bent, Vec::new());
                    for contact in contacts {
                        let on = contact.on.about(contact.at - centre);
                        if contact.at.dot(toward) > stands {
                            bent.add(on, 1.0);
                        }
                        let (least, all) = contact.share(stands, toward);
                        if least < all {
                            spread.push((on, least, all));
                        } else {
                            whole.add(on, all);
                        }
                    }
                    let mut sheared = least_shear(&cut.patch, toward, whole, &spread);
                    sheared.linear += toward * (bent.linear - sheared.linear).dot(toward);
                    let plane = Plane::own(toward, material.seam);
                    let read =
                        |carried| (cut.patch).reading(cut.area, toward, &plane, carried, friction);
                    let (tension, tensile) = read(cut.patch.past_thrust(bent, toward)).modes[0];
                    let (shear, sliding) = read(sheared).modes[1];
                    most = most.max(tension / tensile).max(shear / sliding);
                }
            }
        }
        most
    }
}

/// What `contacts` put on a chunk together, about `centre`.
fn total(contacts: &[Contact], centre: DVec3) -> Wrench {
    let mut total = Wrench::default();
    for contact in contacts {
        total.add(contact.on.about(contact.at - centre), 1.0);
    }
    total
}

#[cfg(test)]
mod tests;
