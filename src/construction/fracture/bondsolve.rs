//! The joint law of the game's environment destruction model (game state only).
//!
//! A joint is a compliant patch over its authored contact polygon between two rigid nodes
//! ([`Edge`]): area moments integrate affine displacement, vertices bound traction, and root
//! plates declare equivalent disks. [`super::parts`] assembles these edges between parts and
//! solves them; the construction design's "Parts decide what stands" owns that model. A bond is
//! read on each plane its seam is read on ([`Edge::reading`], [`super::Joint::planes`]).

use bevy::math::{DMat3, DVec3};

use super::{Cause, Plane, Seam};

/// A force and moment, or a translation and rotation. SI units, with the origin at a node centre.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Wrench {
    pub linear: DVec3,
    pub angular: DVec3,
}

impl Wrench {
    pub(crate) fn at(force: DVec3, arm: DVec3) -> Self {
        Self {
            linear: force,
            angular: arm.cross(force),
        }
    }

    pub(crate) fn add(&mut self, other: Self, scale: f64) {
        self.linear += other.linear * scale;
        self.angular += other.angular * scale;
    }

    /// This wrench about a point it acts at `arm` from.
    pub(crate) fn about(self, arm: DVec3) -> Self {
        Self {
            linear: self.linear,
            angular: self.angular + arm.cross(self.linear),
        }
    }

    fn point(self, arm: DVec3) -> DVec3 {
        self.linear + self.angular.cross(arm)
    }
}

/// One rigid node: a part. The caller fixes buried matter; a free owner has its rigid
/// acceleration removed from the loads, so its nullspace carries no resultant force or moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Node {
    pub centre: DVec3,
    pub fixed: bool,
}

/// Whether `a` and `b` hold the same bits: negative zero never stands for zero, nor one NaN
/// payload for another.
fn same_floats(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

fn same_vector(a: DVec3, b: DVec3) -> bool {
    same_floats(&a.to_array(), &b.to_array())
}

/// `x` changed in one bit: its lowest, and for a zero its sign, which `==` cannot see.
#[cfg(test)]
pub(crate) fn bits_apart(x: f64) -> Vec<(&'static str, f64)> {
    let mut apart = vec![("lowest bit", f64::from_bits(x.to_bits() ^ 1))];
    if x == 0.0 {
        apart.push(("sign of zero", -x));
    }
    apart
}

impl Node {
    /// Whether `other` is this node bit for bit.
    pub(crate) fn same_bits(&self, other: &Self) -> bool {
        let Self { centre, fixed } = *self;
        same_vector(centre, other.centre) && fixed == other.fixed
    }
}

/// Area moments and boundary of one authored contact face, in the construction frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Patch {
    pub centre: DVec3,
    /// Integral of the normal-displacement rotation quadratic, divided by area, m².
    bending: DMat3,
    /// Integral of r² over the area, divided by area, m²: its squared polar radius of gyration.
    pub polar: f64,
    rim: Rim,
}

#[derive(Clone, Debug, PartialEq)]
enum Rim {
    Circle(f64),
    Polygon(std::sync::Arc<[DVec3]>),
}

pub(super) fn outer(v: DVec3) -> DMat3 {
    DMat3::from_cols(v * v.x, v * v.y, v * v.z)
}

/// A convex polygon's area, m², and centroid: its corners `face` in order about unit `normal`,
/// summed over the fan of triangles from its first corner, each triangle's area its cross product
/// along `normal`. A baked face is checked against it ([`Patch::face`]); a seam foot is built from
/// it (`breakage::seam_foot`).
pub(crate) fn polygon(face: &[bevy::math::Vec3], normal: DVec3) -> (f64, DVec3) {
    let origin = face[0].as_dvec3();
    let (mut area, mut first) = (0.0, DVec3::ZERO);
    for pair in face[1..].windows(2) {
        let (p, q) = (pair[0].as_dvec3() - origin, pair[1].as_dvec3() - origin);
        let triangle = normal.dot(p.cross(q)).abs() / 2.0;
        area += triangle;
        first += (p + q) * (triangle / 3.0);
    }
    (area, origin + first / area)
}

impl Patch {
    /// Equivalent circular footprints are explicit root-plate data; analytical fixtures also
    /// use disks. Authored chunk contacts use their actual polygon through `Self::face`.
    fn circle(centre: DVec3, normal: DVec3, area: f64) -> Self {
        let second = area / (4.0 * std::f64::consts::PI);
        Self {
            centre,
            bending: (DMat3::IDENTITY - outer(normal)) * second,
            polar: 2.0 * second,
            rim: Rim::Circle((area / std::f64::consts::PI).sqrt()),
        }
    }

    /// The patch over a baked joint's convex face ([`polygon`]). The load gate checks the baked
    /// area and centre against the hull overlap; disagreement beyond boundary rounding requires
    /// rebaking.
    pub(crate) fn face(joint: &super::Joint, face: &[bevy::math::Vec3]) -> Result<Self, String> {
        if let super::Bond::AreaShare {
            footprint_area,
            footprint_centroid,
            ..
        } = joint.bond
        {
            return Ok(Self::circle(
                footprint_centroid.as_dvec3(),
                joint.normal.as_dvec3().normalize(),
                f64::from(footprint_area),
            ));
        }
        if face.len() < 3 {
            return Err(
                "centroid/normal: no shared contact polygon; the interface must lie on both hulls"
                    .into(),
            );
        }
        let normal = joint.normal.as_dvec3().normalize();
        let (area, centre) = polygon(face, normal);
        let perimeter: f64 = face
            .iter()
            .zip(face.iter().cycle().skip(1))
            .map(|(p, q)| f64::from(p.distance(*q)))
            .sum();
        let tolerance = f64::from(super::ON_PLANE);
        if !area.is_finite()
            || area <= 0.0
            || (area - f64::from(joint.area)).abs() > perimeter * tolerance
        {
            return Err(format!(
                "area: baked {} m², hull overlap {area} m²; the two must agree",
                joint.area
            ));
        }
        if centre.distance(joint.centroid.as_dvec3()) > tolerance {
            return Err(format!(
                "centroid: baked {:?}, hull overlap {centre}; the two must agree",
                joint.centroid
            ));
        }
        Self::moments(face, normal, area, centre).ok_or_else(|| {
            "area moments: degenerate contact polygon; the interface must be nondegenerate".into()
        })
    }

    /// The second moments, as [`Patch`] keeps them, of this patch's face, of unit `normal`, seen
    /// along unit `toward` onto the plane square to it: a grained seam's shadow
    /// ([`super::Grained`]). DERIVED: projecting along `t`, `toward`, maps `r` to `P r`,
    /// `P = I − t tᵀ`, and scales each area element alike, so the per-area tensor
    /// `S = ∫ r rᵀ dA / A` becomes `P S P`. The shadow keeps the patch's centre and rim: a traction
    /// gradient and a twist's arm square to `t` read the rim's own corners `r` as they read `P r`
    /// ([`Self::traction`]).
    fn shadow(&self, normal: DVec3, toward: DVec3) -> (DMat3, f64) {
        assert!(
            matches!(self.rim, Rim::Polygon(_)),
            "a grained seam's face is a polygon: a disk is an area share's footprint or a \
             fixture's, and neither holds by a grain"
        );
        let face = (DMat3::IDENTITY - outer(normal)) * self.polar - self.bending;
        let project = DMat3::IDENTITY - outer(toward);
        let second = project * face * project;
        let polar = second.x_axis.x + second.y_axis.y + second.z_axis.z;
        (project * polar - second, polar)
    }

    /// The corners of this patch's face, of unit `normal`, from its centre. A declared circular
    /// footprint gives its rim at Resolution 32 sites, which bound the angular discretization cost.
    pub(crate) fn corners(&self, normal: DVec3) -> Vec<DVec3> {
        match &self.rim {
            Rim::Polygon(points) => points.to_vec(),
            Rim::Circle(radius) => {
                const SITES: usize = 32;
                let axis = if normal.x.abs() < 0.5 {
                    DVec3::X
                } else {
                    DVec3::Y
                };
                let u = normal.cross(axis).normalize();
                let v = normal.cross(u);
                (0..SITES)
                    .map(|i| {
                        let angle = std::f64::consts::TAU * i as f64 / SITES as f64;
                        radius * (u * angle.cos() + v * angle.sin())
                    })
                    .collect()
            }
        }
    }

    /// The second moments `plane`, one a seam over this face of unit `normal` is read on, is read
    /// by: the face's own, or its shadow's ([`Self::shadow`]).
    fn seen(&self, normal: DVec3, plane: &Plane) -> (DMat3, f64) {
        if plane.share == 1.0 {
            (self.bending, self.polar)
        } else {
            self.shadow(normal, plane.normal)
        }
    }

    /// What `plane` of a whole bond over this face, of unit `normal` and `area` m², bears
    /// ([`Bearing`]).
    ///
    /// DERIVED: a push that lifts the face to nothing along one edge, `ν` across it and `e` from the
    /// centre, stands at `−S ν / e`, `S` the second moments per area. Pushes at those points, on top
    /// of the full uniform pull, make every wrench along the normal that [`Self::reading`]'s tension
    /// allows and no other. That pull acts at the centre when each point takes its edge's triangle
    /// with the centre of it (the divergence theorem over the face). Exact for a seam that bends as
    /// strongly as it pulls; one that bends stronger has its points out by the ratio, exact while it
    /// is pulled and over the reading by up to that ratio while it is pressed.
    pub(crate) fn bears(&self, area: f64, normal: DVec3, plane: &Plane) -> Bearing {
        let toward = plane.normal;
        let (bending, polar) = self.seen(normal, plane);
        let second = (DMat3::IDENTITY - outer(toward)) * polar - bending;
        let [tensile, cohesion] = JointStrength::of(Some(&plane.seam), 0.0).limits(0.0);
        let out = f64::from(plane.seam.bending) / tensile;
        let corners = self.corners(normal);
        // Per edge, `ν` times its length and twice its triangle, both signed as the corners turn.
        let edges: Vec<(DVec3, f64)> = (corners.iter().zip(corners.iter().cycle().skip(1)))
            // The bake rounds corners to a micrometre: a shorter edge has no direction.
            .filter(|(p, q)| p.distance(**q) > f64::from(super::ON_PLANE))
            .map(|(&p, &q)| {
                let across = (q - p).cross(toward);
                (across, across.dot(p))
            })
            .collect();
        let whole: f64 = edges.iter().map(|(_, twice)| twice).sum();
        let area = area * plane.share;
        Bearing {
            pulls: (edges.into_iter())
                .map(|(across, twice)| {
                    let at = second * across * (-out / twice);
                    (at, tensile * area * twice / whole)
                })
                .collect(),
            slide: cohesion * area,
            arm: polar.sqrt(),
        }
    }

    /// The affine spring field's tractions, Pa ([`Traction`]), over a face of this patch's centre
    /// and rim, of second moments `bending` and `polar` (the patch's own, or a shadow's,
    /// [`Self::shadow`]) and of `area`, read toward unit `toward`. A convex polygon's extrema lie
    /// at vertices. A declared circular footprint has the analytical rim extrema.
    fn traction(
        &self,
        (bending, polar): (DMat3, f64),
        area: f64,
        carried: Wrench,
        toward: DVec3,
    ) -> Traction {
        let axial = carried.linear.dot(toward);
        let twist = carried.angular.dot(toward);
        let bend = carried.angular - toward * twist;
        let force = (carried.linear - toward * axial) / area;
        let gradient = toward.cross((bending + outer(toward)).inverse() * bend) / area;
        let (peak, shear) = match &self.rim {
            Rim::Circle(radius) => (
                gradient.length() * radius,
                force.length() + twist.abs() * radius / (area * polar),
            ),
            Rim::Polygon(corners) => {
                corners
                    .iter()
                    .fold((f64::NEG_INFINITY, 0.0_f64), |(peak, shear), &r| {
                        (
                            peak.max(gradient.dot(r)),
                            shear
                                .max((force + toward.cross(r) * (twist / (area * polar))).length()),
                        )
                    })
            }
        };
        Traction {
            pull: axial / area,
            bending: peak,
            shear,
        }
    }

    /// The reading of `plane` under `carried` ([`Reading`]), one plane a seam over this face, of
    /// unit `normal` and `area` m², is read on: over the face where the plane is the seam's own,
    /// else over the face's shadow ([`Self::shadow`]), of `plane.share` its area. Its tension reads
    /// against its tensile strength ([`Traction::tension`]), its shear against its cohesion plus
    /// `friction` on its compression, and its fracture energies over its area.
    pub(crate) fn reading(
        &self,
        area: f64,
        normal: DVec3,
        plane: &Plane,
        carried: Wrench,
        friction: f64,
    ) -> Reading {
        let second = self.seen(normal, plane);
        let area = area * plane.share;
        let traction = self.traction(second, area, carried, plane.normal);
        let compression = (-carried.linear.dot(plane.normal) / area).max(0.0);
        let [tensile, sliding] = JointStrength::of(Some(&plane.seam), friction).limits(compression);
        Reading {
            modes: [
                (traction.tension(&plane.seam), tensile),
                (traction.shear, sliding),
            ],
            work: [
                area * f64::from(plane.seam.fracture_energy),
                area * f64::from(plane.seam.shear.energy),
            ],
        }
    }

    /// `carried` toward this face's unit `normal`, its compression standing where in the face it
    /// leaves the least bending, and taken out with what it holds there; a pull is left as it is.
    /// DERIVED, statics: a push `c` at `r` from the centre holds the couple `c n × r`, so at
    /// `(m × n) / c` it holds all of a bending `m`, and off the face its nearest point holds the
    /// most of it.
    pub(crate) fn past_thrust(&self, carried: Wrench, normal: DVec3) -> Wrench {
        let push = -carried.linear.dot(normal);
        if push <= 0.0 {
            return carried;
        }
        let bend = carried.angular - normal * carried.angular.dot(normal);
        let stands = self.nearest(bend.cross(normal) / push, normal);
        Wrench {
            linear: carried.linear + normal * push,
            angular: carried.angular - normal.cross(stands) * push,
        }
    }

    /// The point of this face, of unit `normal`, nearest `r`, a point of its plane; both from its
    /// centre.
    fn nearest(&self, r: DVec3, normal: DVec3) -> DVec3 {
        let corners = match &self.rim {
            Rim::Circle(radius) => return r.clamp_length_max(*radius),
            Rim::Polygon(corners) => corners,
        };
        let edges = || corners.iter().zip(corners.iter().cycle().skip(1));
        // The inside is one side of every edge, whichever way the corners turn about `normal`.
        let side = |(p, q): (&DVec3, &DVec3)| normal.cross(*q - *p).dot(r - *p);
        if edges().all(|edge| side(edge) >= 0.0) || edges().all(|edge| side(edge) <= 0.0) {
            return r;
        }
        (edges())
            .map(|(&p, &q)| {
                let along = q - p;
                p + along * ((r - p).dot(along) / along.length_squared()).clamp(0.0, 1.0)
            })
            .min_by(|a, b| a.distance_squared(r).total_cmp(&b.distance_squared(r)))
            .expect("a face has corners")
    }

    /// The patch over convex `face`, its corners in order about unit `normal`, of area `area` and
    /// centroid `centre` ([`polygon`]); `None` where its area moments are degenerate (a sliver).
    pub(crate) fn moments(
        face: &[bevy::math::Vec3],
        normal: DVec3,
        area: f64,
        centre: DVec3,
    ) -> Option<Self> {
        let corners: Vec<_> = face.iter().map(|p| p.as_dvec3() - centre).collect();
        let mut second = DMat3::ZERO;
        for (p, q) in corners.iter().zip(corners.iter().cycle().skip(1)) {
            let triangle = normal.dot(p.cross(*q)).abs() / 2.0;
            second += (outer(*p) + outer(*q) + outer(*p + *q)) * (triangle / 12.0);
        }
        second /= area;
        let polar = second.x_axis.x + second.y_axis.y + second.z_axis.z;
        let bending = (DMat3::IDENTITY - outer(normal)) * polar - second;
        let determinant = (bending + outer(normal)).determinant();
        (determinant.is_finite() && determinant > 0.0).then(|| Self {
            centre,
            bending,
            polar,
            rim: Rim::Polygon(corners.into()),
        })
    }
}

/// What one plane of a whole bond bears ([`Patch::bears`]).
#[derive(Clone, Debug)]
pub(crate) struct Bearing {
    /// Points of the plane from the patch's centre, m, each with the pull it bears along the plane's
    /// normal, N; it bears any push.
    pub pulls: Vec<(DVec3, f64)>,
    /// What it bears along the plane, N.
    pub slide: f64,
    /// The arm that slide has against a twist, m: the plane's radius of gyration.
    pub arm: f64,
}

/// Authored faces in joint order. Circular test fixtures explicitly declare their geometry;
/// a production graph cannot silently substitute a disk for a missing face.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Geometry {
    /// Per joint ([`super::Rows`]): the kind's baked joints', then the site's seam feet's.
    Faces(super::Rows<Patch>),
    #[cfg(test)]
    CircularFixture,
}

impl Geometry {
    /// The same baked faces with `feet` the site's seam feet's; a fixture's disks stand for both.
    pub(crate) fn sited(&self, feet: Vec<Patch>) -> Self {
        match self {
            Self::Faces(patches) => Self::Faces(patches.with_own(feet)),
            #[cfg(test)]
            Self::CircularFixture => Self::CircularFixture,
        }
    }

    /// The site's seam feet's faces.
    pub(crate) fn feet(&self) -> &[Patch] {
        match self {
            Self::Faces(patches) => patches.own(),
            #[cfg(test)]
            Self::CircularFixture => &[],
        }
    }

    pub(super) fn patch(&self, _joint: &super::Joint, index: usize) -> Patch {
        match self {
            Self::Faces(patches) => patches[index].clone(),
            #[cfg(test)]
            Self::CircularFixture => {
                let (centre, area) = _joint.patch();
                Patch::circle(
                    centre.as_dvec3(),
                    _joint.normal.as_dvec3().normalize(),
                    f64::from(area),
                )
            }
        }
    }
}

/// An area-integrated linear elastic connection. Compliance is the sum of both sides' levers over
/// their moduli along the normal: `kn = A / (la/Ea + lb/Eb)`, and likewise for shear with `G`
/// ([`joint_edge`]). A ground connection has only the occupied side's compliance.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edge {
    pub a: usize,
    pub b: Option<usize>,
    pub centre: DVec3,
    pub normal: DVec3,
    pub area: f64,
    pub patch: Patch,
    /// Normal and tangential stiffness integrated over the area, N/m.
    pub normal_stiffness: f64,
    pub shear_stiffness: f64,
    /// Pair friction of a push-only joint (a rest or a cracked seam); `None` for a bond.
    pub push: Option<f64>,
    /// A slipping push-only joint's saturated friction per newton of its compression `N`; its
    /// tangential stiffness is then zero.
    pub friction: Option<Friction>,
}

/// Coulomb friction of a slipping patch, linear in its compression `N`: the carried wrench gains
/// `force N` at the patch's pressure centre and the couple `twist N` about its normal, so the
/// pressure-centre offset adds `(M⊥ × n) × force` from the patch's elastic bending `M⊥`
/// (DERIVED: a force `force N` at `r = (M⊥ × n) / N`). The term is not symmetric.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Friction {
    /// μ cos φ t, t the unit direction of the patch's slip: carried along it.
    pub force: DVec3,
    /// μ sin φ s ρ n, m: the twisting share, about the patch normal.
    pub twist: DVec3,
}

impl Edge {
    /// Whether `other` is this edge bit for bit but for its node indices: the caller compares the
    /// nodes they name ([`Node::same_bits`]). Every field is destructured, so a field added to an
    /// edge or its patch cannot go uncompared.
    pub(crate) fn same_bits(&self, other: &Self) -> bool {
        let Self {
            a: _,
            b,
            centre,
            normal,
            area,
            patch,
            normal_stiffness,
            shear_stiffness,
            push,
            friction,
        } = self;
        let Patch {
            centre: patch_centre,
            bending,
            polar,
            rim,
        } = patch;
        b.is_some() == other.b.is_some()
            && same_vector(*centre, other.centre)
            && same_vector(*normal, other.normal)
            && same_floats(
                &[*area, *polar, *normal_stiffness, *shear_stiffness],
                &[
                    other.area,
                    other.patch.polar,
                    other.normal_stiffness,
                    other.shear_stiffness,
                ],
            )
            && same_vector(*patch_centre, other.patch.centre)
            && same_floats(
                &bending.to_cols_array(),
                &other.patch.bending.to_cols_array(),
            )
            && same_floats(push.as_slice(), other.push.as_slice())
            && match (rim, &other.patch.rim) {
                (Rim::Circle(r), Rim::Circle(s)) => same_floats(&[*r], &[*s]),
                (Rim::Polygon(p), Rim::Polygon(q)) => {
                    p.len() == q.len() && p.iter().zip(q.iter()).all(|(&x, &y)| same_vector(x, y))
                }
                (Rim::Circle(_), Rim::Polygon(_)) | (Rim::Polygon(_), Rim::Circle(_)) => false,
            }
            && match (friction, &other.friction) {
                (Some(Friction { force, twist }), Some(theirs)) => {
                    same_vector(*force, theirs.force) && same_vector(*twist, theirs.twist)
                }
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            }
    }

    /// Every scalar of this edge but its node indices, named. Every field is destructured, so a
    /// field added to an edge or its patch fails to compile here until it is listed or ignored.
    #[cfg(test)]
    fn scalars(&mut self) -> Vec<(String, &mut f64)> {
        fn components<'a>(name: &str, v: &'a mut DVec3) -> [(String, &'a mut f64); 3] {
            let DVec3 { x, y, z } = v;
            [("x", x), ("y", y), ("z", z)].map(|(axis, c)| (format!("{name}.{axis}"), c))
        }
        let Self {
            a: _,
            b: _,
            centre,
            normal,
            area,
            patch:
                Patch {
                    centre: patch_centre,
                    bending,
                    polar,
                    rim,
                },
            normal_stiffness,
            shear_stiffness,
            push,
            friction,
        } = self;
        let mut all: Vec<(String, &mut f64)> = vec![
            ("area".into(), area),
            ("patch.polar".into(), polar),
            ("normal_stiffness".into(), normal_stiffness),
            ("shear_stiffness".into(), shear_stiffness),
        ];
        all.extend(push.as_mut().map(|mu| ("push".into(), mu)));
        all.extend(components("centre", centre));
        all.extend(components("normal", normal));
        all.extend(components("patch.centre", patch_centre));
        let DMat3 {
            x_axis,
            y_axis,
            z_axis,
        } = bending;
        for (axis, column) in [("x", x_axis), ("y", y_axis), ("z", z_axis)] {
            all.extend(components(&format!("patch.bending.{axis}_axis"), column));
        }
        match rim {
            Rim::Circle(radius) => all.push(("patch.rim radius".into(), radius)),
            Rim::Polygon(corners) => {
                *corners = corners.to_vec().into();
                let corners = std::sync::Arc::get_mut(corners).expect("a fresh copy is unique");
                for (k, corner) in corners.iter_mut().enumerate() {
                    all.extend(components(&format!("patch.rim[{k}]"), corner));
                }
            }
        }
        if let Some(Friction { force, twist }) = friction {
            all.extend(components("friction.force", force));
            all.extend(components("friction.twist", twist));
        }
        all
    }

    /// This edge once for each one-bit change of each of its scalars ([`bits_apart`]), and once
    /// for each of its options turned the other way: the changes [`Self::same_bits`] must see.
    #[cfg(test)]
    pub(crate) fn one_bit_apart(&self) -> Vec<(String, Self)> {
        let mut apart = Vec::new();
        for k in 0..self.clone().scalars().len() {
            let mut read = self.clone();
            let (name, x) = read.scalars().swap_remove(k);
            for (change, value) in bits_apart(*x) {
                let mut edge = self.clone();
                *edge.scalars().swap_remove(k).1 = value;
                apart.push((format!("{name} {change}"), edge));
            }
        }
        let mut edge = self.clone();
        edge.push = self.push.xor(Some(0.0));
        apart.push(("push presence".into(), edge));
        let mut edge = self.clone();
        edge.friction = self.friction.xor(Some(Friction {
            force: DVec3::ZERO,
            twist: DVec3::ZERO,
        }));
        apart.push(("friction presence".into(), edge));
        apart
    }

    fn force(&self, displacement: DVec3) -> DVec3 {
        let normal = self.normal * self.normal.dot(displacement);
        normal * self.normal_stiffness + (displacement - normal) * self.shear_stiffness
    }

    /// The patch's corners, in the construction frame ([`Patch::corners`]).
    pub(crate) fn corners(&self) -> Vec<DVec3> {
        let corners = self.patch.corners(self.normal);
        corners.iter().map(|&r| self.centre + r).collect()
    }

    fn couple(&self, rotation: DVec3) -> DVec3 {
        let twist = self.normal * self.normal.dot(rotation);
        self.patch.bending * rotation * self.normal_stiffness
            + twist * (self.shear_stiffness * self.patch.polar)
    }

    /// Integrate the affine displacement over the authored area and its tensor of second moments.
    pub(crate) fn resultant(&self, nodes: &[Node], answer: &[Wrench]) -> Wrench {
        let mut delta = answer[self.a].point(self.centre - nodes[self.a].centre);
        let mut rotation = answer[self.a].angular;
        if let Some(b) = self.b {
            delta -= answer[b].point(self.centre - nodes[b].centre);
            rotation -= answer[b].angular;
        }
        let mut carried = Wrench {
            linear: self.force(delta),
            angular: self.couple(rotation),
        };
        if let Some(friction) = self.friction {
            let compression = -carried.linear.dot(self.normal);
            let bend = carried.angular - self.normal * carried.angular.dot(self.normal);
            carried.linear += friction.force * compression;
            carried.angular +=
                friction.twist * compression + bend.cross(self.normal).cross(friction.force);
        } // A sticking or bonded patch carries through its stiffness alone.
        carried
    }

    /// Recoverable opening and sliding work, J, from the same area integrals.
    pub(crate) fn energy(&self, nodes: &[Node], answer: &[Wrench]) -> (f64, f64) {
        let mut delta = answer[self.a].point(self.centre - nodes[self.a].centre);
        let mut rotation = answer[self.a].angular;
        if let Some(b) = self.b {
            delta -= answer[b].point(self.centre - nodes[b].centre);
            rotation -= answer[b].angular;
        }
        let normal = self.normal.dot(delta);
        let twist = self.normal.dot(rotation);
        (
            self.normal_stiffness * (normal * normal + rotation.dot(self.patch.bending * rotation))
                / 2.0,
            self.shear_stiffness
                * ((delta - self.normal * normal).length_squared()
                    + self.patch.polar * twist * twist)
                / 2.0,
        )
    }

    /// The affine spring field's tractions over its face, Pa ([`Patch::traction`]).
    #[cfg(test)]
    pub(crate) fn stress(&self, carried: Wrench, toward_a: DVec3) -> Traction {
        (self.patch).traction(
            (self.patch.bending, self.patch.polar),
            self.area,
            carried,
            toward_a,
        )
    }

    /// The readings of `joint`, this edge's, under `carried` ([`Readings`]): one per plane its
    /// seam is read on ([`super::Joint::planes`]), at the pair's friction ([`pair_friction`]).
    pub(crate) fn readings(
        &self,
        structure: &super::Structure,
        joint: &super::Joint,
        carried: Wrench,
    ) -> Readings {
        let planes = joint.planes(self.normal);
        assert!(
            !planes.is_empty(),
            "a bond's edge holds by a seam: the part law reads an interface's bonded edges \
             (`Interface::bonded`), the kernel its intact seams"
        );
        let friction = pair_friction(structure, joint);
        (planes.iter())
            .map(|plane| self.reading(plane, carried, friction))
            .collect()
    }

    /// `plane`'s reading under `carried` ([`Patch::reading`]).
    fn reading(&self, plane: &Plane, carried: Wrench, friction: f64) -> Reading {
        (self.patch).reading(self.area, self.normal, plane, carried, friction)
    }
}

/// One plane of a bonded seam read under a field ([`Edge::readings`]).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reading {
    /// Per mode ([`Self::CAUSES`]): its demand and its capacity, Pa.
    pub modes: [(f64, f64); 2],
    /// Per mode: the fracture work that cracks it so, J.
    pub work: [f64; 2],
}

/// One bonded seam's readings, one per plane it is read on ([`Edge::readings`]).
pub(crate) type Readings = smallvec::SmallVec<[Reading; 2]>;

impl Reading {
    /// What a crack in each mode is, in [`Self::modes`]' order.
    const CAUSES: [Cause; 2] = [Cause::Tension, Cause::Shear];

    /// Whether its demand in `mode` is past its capacity.
    pub(crate) fn over_in(&self, mode: usize) -> bool {
        self.modes[mode].0 > self.modes[mode].1
    }

    /// The first mode it is over in, tension first.
    pub(crate) fn over(&self) -> Option<usize> {
        (0..2).find(|&mode| self.over_in(mode))
    }
}

/// A seam's crack, from its planes' readings each with the mode it cracks by: the cause, demand
/// and capacity of the plane that held longest, the least overloaded in its own mode, and the
/// crack's work, J, every plane's in its own mode.
pub(crate) struct Crack {
    pub cause: Cause,
    pub demand: f64,
    pub capacity: f64,
    pub work: f64,
}

impl Crack {
    /// The crack of `planes`, each a reading with the mode it cracks by; at least one.
    pub(crate) fn of<'a>(planes: impl IntoIterator<Item = (&'a Reading, usize)>) -> Self {
        let mut work = 0.0;
        let mut held: Option<(usize, (f64, f64))> = None;
        for (reading, mode) in planes {
            work += reading.work[mode];
            let (demand, capacity) = reading.modes[mode];
            if held.is_none_or(|(_, (d, c))| demand / capacity < d / c) {
                held = Some((mode, (demand, capacity)));
            }
        }
        let (mode, (demand, capacity)) = held.expect("a bonded seam is read on at least one plane");
        Self {
            cause: Reading::CAUSES[mode],
            demand,
            capacity,
            work,
        }
    }
}

/// A patch's tractions, Pa: the pull its mean normal force spreads, positive opening; the peak
/// normal traction its bending adds at the rim; and the peak tangential traction.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Traction {
    pub(crate) pull: f64,
    pub(crate) bending: f64,
    pub(crate) shear: f64,
}

impl Traction {
    /// The pull alone that loads `seam` as hard as these tractions do, Pa, to set against its
    /// [`Seam::tensile`]: a pull reads against the seam's pull strength and the bending against
    /// its bending strength, added linearly (Eurocode 5, EN 1995-1-1:2004+A1:2008 §6.2.3, eq.
    /// 6.17, read in a third-party copy), and a compression closes the rim fibre's bending
    /// tension at the bending strength. A seam of one strength reads its peak rim tension,
    /// `pull + bending`.
    pub(crate) fn tension(&self, seam: &Seam) -> f64 {
        let share = f64::from(seam.tensile) / f64::from(seam.bending);
        self.pull.max(0.0) + share * (self.pull.min(0.0) + self.bending)
    }
}

/// A free body's rigid motion under its loads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Motion {
    centre: DVec3,
    /// Its acceleration, of its centre of mass and about it.
    acceleration: Wrench,
    spin: DVec3,
}

impl Motion {
    /// The motion of `nodes` as one body turning at `spin`, each of a mass, an `own_inertia` about
    /// its centre and an applied wrench there.
    pub(crate) fn of(
        nodes: &[Node],
        masses: &[f64],
        own_inertia: &[DMat3],
        spin: DVec3,
        loads: &[Wrench],
    ) -> Self {
        let mass: f64 = masses.iter().sum();
        let centre: DVec3 = nodes
            .iter()
            .zip(masses)
            .map(|(n, m)| n.centre * m)
            .sum::<DVec3>()
            / mass;
        let mut inertia = DMat3::ZERO;
        let mut total = Wrench::default();
        for (((node, &m), own), &load) in nodes.iter().zip(masses).zip(own_inertia).zip(loads) {
            let r = node.centre - centre;
            inertia += *own + DMat3::from_diagonal(DVec3::splat(m * r.length_squared()))
                - DMat3::from_cols(r * r.x, r * r.y, r * r.z) * m;
            total.add(
                Wrench {
                    linear: load.linear,
                    angular: load.angular + r.cross(load.linear),
                },
                1.0,
            );
        }
        let inverse = inertia.inverse();
        assert!(
            inverse.is_finite(),
            "occupied free matter has finite positive inertia"
        );
        Self {
            centre,
            acceleration: Wrench {
                linear: total.linear / mass,
                angular: inverse * (total.angular - spin.cross(inertia * spin)),
            },
            spin,
        }
    }

    /// The wrench about `centre` that keeps a part of the body in the motion: a part of mass `m`,
    /// centroid `centre` and `own` inertia about it.
    pub(crate) fn keeping(&self, m: f64, centre: DVec3, own: DMat3) -> Wrench {
        let r = centre - self.centre;
        let Wrench { linear, angular } = self.acceleration;
        let spin = self.spin;
        Wrench {
            linear: m * (linear + angular.cross(r) + spin.cross(spin.cross(r))),
            angular: own * angular + spin.cross(own * spin),
        }
    }
}

/// Sum a free owner's applied wrenches once, then remove its rigid acceleration once per node.
/// `own_inertia` is the caller's chunk inertia, about its centroid; spin contributes centrifugal
/// loading and Euler's gyroscopic term. Uniform gravity cancels exactly from internal demand.
pub(crate) fn accelerating_frame(
    nodes: &[Node],
    masses: &[f64],
    own_inertia: &[DMat3],
    spin: DVec3,
    loads: &mut [Wrench],
) {
    let motion = Motion::of(nodes, masses, own_inertia, spin, loads);
    for (((node, &m), own), load) in nodes.iter().zip(masses).zip(own_inertia).zip(loads) {
        load.add(motion.keeping(m, node.centre, *own), -1.0);
    }
}

/// Joint `j` of `structure` as an edge between local nodes `a` (holding the joint's chunk `a`)
/// and `b`. A `push` edge is push-only at pair friction with the bulk compliance; a bond is a
/// fixing's slip slopes where the attachment states them, the bulk compliance otherwise. The
/// bulk bearing beside a fixing is not a second edge: the fixing carries the bond's whole
/// stiffness (ASSUMED, the bonded kernel's choice), and its friction joins its shear capacity.
pub(crate) fn joint_edge(
    structure: &super::Structure,
    j: usize,
    a: usize,
    b: Option<usize>,
    push: bool,
) -> Edge {
    let joint = &structure.joints[j];
    let patch = structure.geometry.patch(joint, j);
    let toward_a = joint_normal(structure, joint);
    let area = f64::from(joint.area);
    let fixing = if push {
        None
    } else {
        joint.seam().and_then(|s| s.fixing)
    };
    let (normal_stiffness, shear_stiffness) = match fixing {
        Some(f) => (area * f64::from(f.normal), area * f64::from(f.shear)),
        None => {
            // A side's lever is its centroid's distance to the joint plane, along the normal it
            // reads its modulus toward: a chain of chunks so joined bends as its member does, a
            // hinge of stiffness `E I` over the spacing (DERIVED; the parts test
            // `a_chain_of_chunks_bends_as_its_member`).
            let compliance = |c: usize, toward: DVec3| {
                let chunk = &structure.chunks[c];
                let lever = (chunk.centroid.as_dvec3() - patch.centre).dot(toward);
                assert!(
                    lever > 0.0,
                    "a convex chunk's centroid lies off the plane of each of its faces, on its \
                     own side, and the load gate refuses a joint whose chunks lie on one side of \
                     it (`breakage::Layout::of`): joint {j}'s chunk {c} is {lever} m from it"
                );
                (
                    lever / chunk.material.young_toward(toward),
                    lever / chunk.material.shear_modulus,
                )
            };
            let (mut normal, mut shear) = compliance(joint.a, toward_a);
            if let super::Side::Chunk(b) = joint.b {
                let other = compliance(b, -toward_a);
                normal += other.0;
                shear += other.1;
            }
            (area / normal, area / shear)
        }
    };
    Edge {
        a,
        b,
        centre: patch.centre,
        normal: toward_a,
        area,
        patch,
        push: push.then(|| pair_friction(structure, joint)),
        friction: None,
        normal_stiffness,
        shear_stiffness,
    }
}

/// The face normal toward chunk `a`, independent of the authored normal's sign. A convex
/// chunk's centroid lies on its own side of each face; a part's centre need not.
pub(crate) fn joint_normal(structure: &super::Structure, joint: &super::Joint) -> DVec3 {
    let direction = joint.normal.as_dvec3().normalize();
    if (structure.chunks[joint.a].centroid - joint.patch().0)
        .as_dvec3()
        .dot(direction)
        >= 0.0
    {
        direction
    } else {
        -direction
    }
}

/// A face's traction limits: unlimited compression in bearing, tension for an intact seam's
/// plane, and cohesion plus Coulomb friction. Bulk crushing is a separate material verdict.
pub(crate) struct JointStrength {
    tensile: f64,
    cohesion: f64,
    friction: f64,
}

impl JointStrength {
    /// The limits of a plane bearing `seam`, none for a rest or a crack, at the joint's pair
    /// `friction` ([`pair_friction`]).
    pub(crate) fn of(seam: Option<&Seam>, friction: f64) -> Self {
        Self {
            tensile: seam.map_or(0.0, |s| f64::from(s.tensile)),
            cohesion: seam.map_or(0.0, |s| f64::from(s.shear.cohesion)),
            friction,
        }
    }

    /// Tension and shear limits, Pa, at the face's compressive stress (Pa).
    pub(crate) fn limits(&self, compression: f64) -> [f64; 2] {
        [self.tensile, self.cohesion + self.friction * compression]
    }

    /// Resistance to a unit rigid translation, N: normal and sliding traction work add
    /// (Yastrebov 2013, Eq. 4.53 and Eq. 4.56; design "Bodies in contact"). `preload` is
    /// positive in tension and stays fixed. A face the translation closes is slid along and
    /// resists by its preload alone: the matter behind it bears the closing.
    pub(crate) fn translation_resistance(
        &self,
        area: f64,
        normal: DVec3,
        direction: DVec3,
        preload: f64,
    ) -> f64 {
        let opening = direction.dot(normal);
        let sliding = direction.cross(normal).length();
        let [tensile, shear] = self.limits((-preload / area).max(0.0));
        let normal_force = if opening > 0.0 {
            (tensile * area - preload).max(0.0)
        } else {
            preload.max(0.0)
        };
        let resistance = normal_force * opening.abs() + shear * area * sliding;
        // `bound::Standing::holding` drops a way early, exactly only while no term is negative.
        assert!(
            resistance.is_finite() && resistance >= 0.0,
            "a joint resists a translation with a finite, non-negative force: {resistance} N at \
             area {area} m², preload {preload} N and shear limit {shear} Pa (the load gates \
             refuse a negative strength, friction or area)"
        );
        resistance
    }
}

/// The friction a joint's two faces hold with. The ground states no friction fact (why
/// `Attachments::holds_anchor` refuses a resting foundation), so a ground joint reads its chunk's
/// own for both faces: a StandIn until the ground states one.
pub(crate) fn pair_friction(structure: &super::Structure, joint: &super::Joint) -> f64 {
    let own = structure.chunks[joint.a].material.friction;
    let other = match joint.b {
        super::Side::Chunk(c) => structure.chunks[c].material.friction,
        super::Side::Ground => own,
    };
    f64::from(crate::substances::pair_friction(own, other))
}
