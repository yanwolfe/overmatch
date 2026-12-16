//! The contact law of a push-only face (a rest or a cracked seam), in the game's environment
//! destruction model (game state only): the one law both levels judge such a face by, the part
//! law between its parts and each set's [`Kernel`](super::Kernel) between its chunks. A face lifts
//! when its resultant pulls, tips when its pressure centre leaves its hull, and slips past its
//! Coulomb friction ([`Slip`]); [`Contacts::verdict`] is the entry. The construction design's
//! "Parts decide what stands" owns the model.

use bevy::math::{DMat3, DVec3};
use std::collections::BTreeMap;

use super::super::bondsolve::{Edge, Friction, Node, Wrench};
use super::super::{ContactCause, Failure};
use super::{IDLE, Interface};

/// A push-only joint sliding at Coulomb friction, fixed at its slip's start (ASSUMED: a slip
/// keeps its direction and never re-sticks). Its friction is `μ N` times these, `N` its own
/// compression in the solved field ([`Friction`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Slip {
    /// cos φ t: `t` the unit direction its chunk `a` moves relative to its far side, φ its
    /// face's slip angle between sliding and twisting.
    pub force: DVec3,
    /// sin φ s ρ n, m: `s` the twist's sense, ρ the patch's polar reach about its face's
    /// pressure centre, `n` its normal toward chunk `a`.
    pub twist: DVec3,
}

impl Slip {
    /// `edge`, a push-only joint's, sliding at its pair friction: no tangential stiffness, and
    /// this slip's friction.
    pub(super) fn slide(&self, edge: &mut Edge) {
        let mu = edge.push.expect("only a push-only joint slips");
        edge.shear_stiffness = 0.0;
        edge.friction = Some(Friction {
            force: self.force * mu,
            twist: self.twist * mu,
        });
    }
}

/// An owner's weight, N, and that weight times its radius of gyration about its centre of mass,
/// N·m: the scales [`IDLE`] is a fraction of. `bodies` are its rigid bodies' masses, centres and
/// inertias about their own centres. An owner whose matter all turned to dust has no body, no load
/// and nothing to judge.
pub(super) fn scale(bodies: impl Iterator<Item = (f64, DVec3, DMat3)> + Clone) -> (f64, f64) {
    if bodies.clone().next().is_none() {
        return (0.0, 0.0);
    }
    let mass: f64 = bodies.clone().map(|(mass, _, _)| mass).sum();
    let centre = bodies.clone().map(|(mass, at, _)| at * mass).sum::<DVec3>() / mass;
    let gyration = bodies
        .map(|(mass, at, i)| {
            (i.x_axis.x + i.y_axis.y + i.z_axis.z) / 2.0 + mass * (at - centre).length_squared()
        })
        .sum::<f64>()
        / mass;
    let weight = mass * f64::from(crate::physical_laws::gravity_mps2());
    (weight, weight * gyration.sqrt())
}

/// A graph's push-only faces as the contact law reads them: its nodes, its edges and their
/// joints, the interfaces grouping those edges ([`Interface::group`]), the slips under way, and
/// its owner's [`scale`].
pub(super) struct Contacts<'a> {
    pub(super) nodes: &'a [Node],
    pub(super) edges: &'a [Edge],
    /// Per edge: its joint.
    pub(super) joints: &'a [usize],
    pub(super) interfaces: &'a [Interface],
    pub(super) slipping: &'a BTreeMap<usize, Slip>,
    pub(super) scale: (f64, f64),
}

impl Contacts<'_> {
    /// The resultant `edges` of `interface` carry in `field`, read from the interface's `a` side
    /// as one face (ASSUMED for a face of several joints): their area-weighted normal, and the
    /// hull of their corners projected on it.
    pub(super) fn face(&self, interface: &Interface, edges: &[usize], field: &[Wrench]) -> Face {
        let nodes = self.nodes;
        let area: f64 = edges.iter().map(|&e| self.edges[e].area).sum();
        let centre = edges
            .iter()
            .map(|&e| self.edges[e].centre * self.edges[e].area)
            .sum::<DVec3>()
            / area;
        let (mut normal, mut force, mut moment) = (DVec3::ZERO, DVec3::ZERO, DVec3::ZERO);
        for &e in edges {
            let edge = &self.edges[e];
            // A carried wrench and its normal flip with the side they are read from.
            let sign = if edge.a == interface.a { 1.0 } else { -1.0 };
            let carried = edge.resultant(nodes, field);
            normal += edge.normal * (sign * edge.area);
            force += carried.linear * sign;
            moment += carried.angular * sign + (edge.centre - centre).cross(carried.linear * sign);
        }
        let normal = normal.normalize();
        let compression = -force.dot(normal);
        Face {
            centre,
            normal,
            compression,
            shear: force + normal * compression,
            bend: moment - normal * moment.dot(normal),
            twist: moment.dot(normal),
            corners: edges
                .iter()
                .flat_map(|&e| self.edges[e].corners())
                .map(|p| p - centre)
                .collect(),
        }
    }

    /// Every push-only face's contact verdict on the solved `field`, whatever bonds share its
    /// interface: a rest bears on its own and never borrows a bond's tension. A face is an
    /// interface's push-only joints whose normals, read from its `a` side, lean the same way as
    /// the face's first joint (a positive dot; ASSUMED), so a body wedged between two faces of
    /// another is judged on each.
    pub(super) fn verdict(&self, field: &[Wrench]) -> Contact {
        let edges = self.edges;
        let mut contact = Contact::default();
        for interface in self.interfaces {
            let toward_a =
                |e: usize| edges[e].normal * if edges[e].a == interface.a { 1.0 } else { -1.0 };
            let mut faces: Vec<Vec<usize>> = Vec::new();
            for &e in &interface.push {
                match faces
                    .iter_mut()
                    .find(|face| toward_a(face[0]).dot(toward_a(e)) > 0.0)
                {
                    Some(face) => face.push(e),
                    None => faces.push(vec![e]),
                }
            }
            for face in &faces {
                self.face_verdict(interface, face, field, &mut contact);
            }
        }
        contact
    }

    /// One face bears as a whole (ASSUMED): it opens when its resultant pulls (lift) or its
    /// pressure centre leaves the hull of its corners (tip). Coulomb friction bounds its whole
    /// friction wrench, about its pressure centre `p`: each patch `i` presses with `Nᵢ` (its own
    /// normal force) at friction `μᵢ`, so the face holds a sliding force up to `F = Σ μᵢ Nᵢ`
    /// and a twist up to `T = Σ μᵢ Nᵢ ρᵢ`, where `ρᵢ² = Qᵢ + |cᵢ − p|²` is the patch's polar
    /// radius of gyration (`Qᵢ`, from its geometry) moved to `p` (DERIVED for uniform pressure as
    /// the root-mean-square reach, which bounds the mean reach by Cauchy–Schwarz). It slips past
    /// the elliptic limit `(f / F)² + (τ / T)² = 1` (ASSUMED: the elliptic approximation of the
    /// limit surface), `f` its sliding and `τ` its twisting demand. A slip keeps the direction
    /// `(cos φ t, sin φ s)` the demand had at its start, `tan φ = (τ / T) / (f / F)`. A face
    /// carrying less than [`IDLE`] is left.
    fn face_verdict(
        &self,
        interface: &Interface,
        joints: &[usize],
        field: &[Wrench],
        contact: &mut Contact,
    ) {
        let edges = self.edges;
        let face = self.face(interface, joints, field);
        let (idle, idle_moment) = (IDLE * self.scale.0, IDLE * self.scale.1);
        let sign = |e: usize| if edges[e].a == interface.a { 1.0 } else { -1.0 };
        let (cause, offset) = if face.compression < -idle {
            (Some(ContactCause::LiftForce), DVec3::ZERO)
        } else if face.compression <= idle {
            // No compression holds it: a bending moment it carries tips it.
            let cause = (face.bend.length() > idle_moment).then_some(ContactCause::Tip);
            (cause, DVec3::ZERO)
        } else {
            // DERIVED: a normal force N at offset r about the centre has the in-plane moment
            // r × (−N n), so r = (M⊥ × n) / N.
            let offset = face.bend.cross(face.normal) / face.compression;
            let cause = (!inside(&face.corners, face.normal, offset)).then_some(ContactCause::Tip);
            (cause, offset)
        };
        if let Some(cause) = cause {
            contact
                .opened
                .extend((joints.iter()).map(|&e| Failure::contact(self.joints[e], cause)));
            return;
        }
        let under_way = joints.iter().find_map(|&e| {
            let slip = self.slipping.get(&self.joints[e])?;
            Some((slip.force * sign(e), slip.twist * sign(e)))
        });
        if let Some((force, twist)) = under_way {
            // A rest that joins a slipping face slips with it (ASSUMED: at the reach of the
            // rest it joined).
            for &e in joints {
                let joint = self.joints[e];
                if !self.slipping.contains_key(&joint) {
                    contact.slips.push((
                        joint,
                        Slip {
                            force: force * sign(e),
                            twist: twist * sign(e),
                        },
                    ));
                }
            }
            return;
        }
        let pressure = face.centre + offset;
        let flat = |r: DVec3| r - face.normal * r.dot(face.normal);
        let mut reach = Vec::with_capacity(joints.len());
        let (mut sliding, mut twisting) = (0.0, 0.0);
        for &e in joints {
            let edge = &edges[e];
            let pressing = -edge.resultant(self.nodes, field).linear.dot(edge.normal);
            let rho = (edge.patch.polar + flat(edge.centre - pressure).length_squared()).sqrt();
            let held = edge.push.expect("a push edge states its friction") * pressing.max(0.0);
            sliding += held;
            twisting += held * rho;
            reach.push(rho);
        }
        let f = face.shear.length();
        // The twist about the pressure centre: the face's own, less its shear's moment there.
        let tau = face.twist - flat(offset).cross(face.shear).dot(face.normal);
        let lever = if sliding > idle {
            twisting / sliding
        } else {
            reach.iter().sum::<f64>() / reach.len() as f64
        };
        let holds = if sliding > idle {
            (f / sliding).powi(2) + (tau / twisting).powi(2) <= 1.0
        } else {
            f <= idle && tau.abs() <= idle_moment
        };
        if holds {
            return; // Friction holds it.
        }
        let demand = DVec3::new(f, tau.abs() / lever, 0.0).normalize();
        let along = if f > 0.0 { face.shear / f } else { DVec3::ZERO };
        for (&e, rho) in joints.iter().zip(reach) {
            contact.slips.push((
                self.joints[e],
                Slip {
                    force: along * (demand.x * sign(e)),
                    twist: face.normal * (demand.y * tau.signum() * rho * sign(e)),
                },
            ));
        }
    }
}

/// One contact pass's changes.
#[derive(Default)]
pub(super) struct Contact {
    /// Faces that lift or tip: their joints separate.
    pub(super) opened: Vec<Failure>,
    /// Joints that start slipping.
    pub(super) slips: Vec<(usize, Slip)>,
}

/// What a set of an interface's joints carries, as one face.
pub(super) struct Face {
    /// Its area-weighted centre.
    centre: DVec3,
    /// Area-weighted unit normal, toward the interface's `a` node.
    normal: DVec3,
    /// N, positive pressing.
    pub(super) compression: f64,
    /// The force in its plane, N, from its `a` node's side: along that node's slip.
    shear: DVec3,
    /// The moment about its centre in its plane, N·m.
    bend: DVec3,
    /// The moment about its normal through its centre, N·m.
    twist: f64,
    /// Its joints' corners, relative to its centre.
    corners: Vec<DVec3>,
}

/// Whether `point`, projected on the plane normal to `normal`, lies within the convex hull of
/// `corners` projected likewise. Fewer than three distinct corners bound no area.
fn inside(corners: &[DVec3], normal: DVec3, point: DVec3) -> bool {
    let u = normal.any_orthonormal_vector();
    let v = normal.cross(u);
    let flat = |p: DVec3| (p.dot(u), p.dot(v));
    let mut points: Vec<(f64, f64)> = corners.iter().map(|&p| flat(p)).collect();
    points.sort_by(|a, b| a.partial_cmp(b).expect("corners are finite"));
    points.dedup();
    if points.len() < 3 {
        return false;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    // Andrew's monotone chain: a counter-clockwise hull.
    let mut hull: Vec<(f64, f64)> = Vec::new();
    for pass in [false, true] {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &(f64, f64)>> = if pass {
            Box::new(points.iter().rev())
        } else {
            Box::new(points.iter())
        };
        for &p in ordered {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    let p = flat(point);
    hull.len() >= 3
        && hull
            .iter()
            .zip(hull.iter().cycle().skip(1))
            .all(|(&a, &b)| cross(a, b, p) >= 0.0)
}
