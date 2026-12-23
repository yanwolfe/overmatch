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
//!   statics; the chunk's own matter bends between them), and those that all but coincide are one
//!   ([`APART`]). Each is read from both its sides, and what stands on it lies past it from neither.
//! - **Tension** is what bending the compression across the plane cannot hold: brickwork parts
//!   where its thrust leaves it, not where a rim opens ([`Patch::past_thrust`]).
//! - **Shear** is the least that any spread of the patches the plane runs through leaves on it
//!   ([`Along::share`], [`least_shear`]): a contact is known by its resultant, not by how its push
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
        })
    }

    /// Where it stands along unit `axis`.
    fn along(&self, axis: DVec3) -> Along {
        let (near, far) = (self.points.iter())
            .map(|p| p.dot(axis))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(near, far), x| {
                (near.min(x), far.max(x))
            });
        Along {
            near,
            at: self.at.dot(axis),
            far,
        }
    }
}

/// Resolution: planes this near each other, m, are one plane, and what stands this near one stands
/// on it. A force bends a section by itself times that at most between the two, a hundredth of what
/// it does over the decimetre a chunk's least lever is.
const APART: f64 = 1e-3;

/// Where a contact's first point, its resultant and its last point stand along an axis, m.
#[derive(Clone, Copy, Debug)]
struct Along {
    near: f64,
    at: f64,
    far: f64,
}

impl Along {
    /// It from a plane at `stands`, toward the axis or, `back`, against it.
    fn beside(self, stands: f64, back: bool) -> Self {
        let Self { near, at, far } = self;
        if back {
            Self {
                near: stands - far,
                at: stands - at,
                far: stands - near,
            }
        } else {
            Self {
                near: near - stands,
                at: at - stands,
                far: far - stands,
            }
        }
    }

    /// Whether its resultant lies past the plane it is from.
    fn past(&self) -> bool {
        self.at > APART
    }

    /// The least and the most share of the contact that can lie past the plane it is from, its
    /// resultant where it is: all or nothing where the plane does not run through its points.
    /// DERIVED, statics, with its resultant `at` past the plane: the least is `at / far` at its
    /// farthest point, the rest on the plane; before the plane the same holds of what does not lie
    /// past it.
    fn share(&self) -> (f64, f64) {
        let &Self { near, at, far } = self;
        if near < -APART && far > APART {
            ((at / far).max(0.0), (1.0 - at / near).min(1.0))
        } else {
            let past = if self.past() { 1.0 } else { 0.0 };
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
    /// Its centre of mass in the construction frame, m.
    centre: DVec3,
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
}

impl Cut {
    /// None where the plane across `normal` through `centre` cuts `block` in no face, or in a sliver.
    fn of(block: &Block, centre: DVec3, normal: DVec3) -> Option<Self> {
        let face = block.cross_section(centre.as_vec3(), normal.as_vec3());
        if face.len() < 3 {
            return None;
        }
        let (area, middle) = polygon(&face, normal);
        let patch = Patch::moments(&face, normal, area, middle)?;
        Some(Self {
            normal,
            area,
            patch,
        })
    }
}

impl Sections {
    /// The sections of `block` across the axes of `frame`, its principal ones; none where one of
    /// them is a sliver.
    pub(crate) fn of(block: &Block, frame: DQuat) -> Option<Self> {
        let about = block.center().as_dvec3();
        let whole = block.matter(about);
        let centre = about + whole.centroid();
        let cut = |axis: DVec3| Cut::of(block, centre, (frame * axis).normalize());
        Some(Self {
            volume: whole.volume,
            centre,
            tensor: whole.tensor(),
            cuts: [cut(DVec3::X)?, cut(DVec3::Y)?, cut(DVec3::Z)?],
        })
    }

    /// The work that opens every unit face in the chunk, J: all that holds its matter together.
    /// It leaves out the friction of units sliding apart, for which the game has no law.
    pub(crate) fn work(&self, material: &Material, units: UnitFormat) -> f64 {
        self.volume * units.faces() * f64::from(material.seam.fracture_energy)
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
        let readings = self.readings(block, material, spin, contacts, contacts);
        (readings.iter())
            .map(|(demand, capacity)| demand / capacity)
            .fold(0.0, f64::max)
    }

    /// The share of a press that leaves each section of the chunk what it holds, `with` its contacts
    /// under the press and `without` them without it, the rest as in [`Self::overload`]: `None` where
    /// a section is past its strength without the press, so no bound on it would help, and infinite
    /// where the press asks none for more.
    ///
    /// Section by section: the one the chunk's own weight asks most need not be the one the press
    /// parts, so the overloads with and without it say nothing of the share. DERIVED: the line
    /// between a section's two readings, exact where what it is asked grows in proportion with the
    /// press. Elsewhere the next step reads what the bound left, which need not correct it: under a
    /// strong side squeeze the share alternates between part of the true one and none, the chunk
    /// rigid; the bounded steps still count work, so it is still crushed.
    pub(crate) fn share(
        &self,
        block: &Block,
        material: &Material,
        spin: DVec3,
        with: &[Contact],
        without: &[Contact],
    ) -> Option<f64> {
        let spare = |contacts| {
            let readings = self.readings(block, material, spin, contacts, with);
            (readings.into_iter()).map(|(demand, capacity)| capacity - demand)
        };
        let mut share = f64::INFINITY;
        for (alone, pressed) in spare(without).zip(spare(with)) {
            if alone <= 0.0 {
                return None;
            }
            if pressed < alone {
                share = share.min(alone / (alone - pressed));
            }
        }
        Some(share)
    }

    /// What each section is asked and holds under `contacts`, Pa, in each mode from each of its
    /// sides, across the planes that `across` gives (module doc): in one order for one `across`.
    fn readings(
        &self,
        block: &Block,
        material: &Material,
        spin: DVec3,
        contacts: &[Contact],
        across: &[Contact],
    ) -> Vec<(f64, f64)> {
        let density = f64::from(material.density);
        let friction = f64::from(material.friction);
        let mut total = Wrench::default();
        for contact in contacts {
            total.add(contact.on.about(contact.at - self.centre), 1.0);
        }
        // Under the contacts alone: its weight moves every part of it alike and bends none.
        let motion = Motion::of(
            &[Node {
                centre: self.centre,
                fixed: false,
            }],
            &[density * self.volume],
            &[self.tensor * density],
            spin,
            &[total],
        );
        let mut readings = Vec::new();
        for cut in &self.cuts {
            let normal = cut.normal;
            let along: Vec<Along> = contacts.iter().map(|on| on.along(normal)).collect();
            let mut planes: Vec<f64> = (across.iter())
                .map(|on| on.along(normal))
                .flat_map(|on| [on.near, on.at, on.far])
                .collect();
            planes.sort_unstable_by(f64::total_cmp);
            planes.dedup_by(|next, kept| *next - *kept < APART);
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
                let mut rest = total.about(self.centre - centre);
                rest.add(kept, -1.0);
                for (toward, back, kept) in [(normal, false, kept), (-normal, true, rest)] {
                    let mut bent = Wrench::default();
                    bent.add(kept, -1.0);
                    let (mut whole, mut spread) = (bent, Vec::new());
                    for (contact, along) in contacts.iter().zip(&along) {
                        let on = contact.on.about(contact.at - centre);
                        let along = along.beside(stands, back);
                        if along.past() {
                            bent.add(on, 1.0);
                        }
                        let (least, all) = along.share();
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
                    readings.extend([
                        read(cut.patch.past_thrust(bent, toward)).modes[0],
                        read(sheared).modes[1],
                    ]);
                }
            }
        }
        readings
    }
}

#[cfg(test)]
mod tests;
