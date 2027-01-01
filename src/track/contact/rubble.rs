//! Constructions and rubble under the running gear, in the game's tank driving physics (game state
//! only). The terrain field ([`crate::track::oracle::BlockField`]) is the heightmap and the authored
//! blocks; a construction's elements and standing chunks and every loose piece are Avian colliders
//! the field never holds. [`RubbleBodies`] snapshots the nearby solids the belt bears on, shared by
//! every driving source, and the belt's sampled support reads each through a convex shape check
//! over every link's footprint ([`RubbleBodies::in_slabs`]) at the ground's own per-metre spring.
//!
//! **Who takes the reaction.**
//! - **A loose body** (`super::run_face::loose`): the belt's face carries it, at most at the load
//!   the support reads on it here, and the support sets it aside.
//! - **Any other dynamic body** (another tank's hull, a launched turret): the whole opposite
//!   reaction as a force over the step ([`reactions`]). The explicit spring is stable for a body
//!   while `dt² k / m + 2 dt c / m` stays under 4 (the shipped margin:
//!   `.agents/docs/design/track-model/track-contact.md`, "The boundary, one rule").
//! - **Fixed matter**: standing construction ([`super::StandingConstruction`]) is asked what it
//!   returns ([`RubbleBodies::asks`], [`super::FixedMatter`]); any other static body returns what
//!   presses it.
//!
//! - **What the belt bears on** ([`RubbleQuery::supports`]): solid, layer-compatible colliders,
//!   except [`crate::track::terrain::FieldSurface`] geometry already represented by the field.
//!   Callers exclude self-support by identity ([`RubbleBodies::select_source`]).
//! - **The footprint check**: a link's slab ([`Slab`]) is the volume its field probes sweep, made
//!   solid across the true shoe width. Six support points reject separated shapes; the convex
//!   adapter then clips entry faces to that envelope. Narrow pieces and empty corners are
//!   resolved by their actual projected coverage, independently of the probe columns.
//! - **One support law**: `super::world_contact::convex` partitions overlapping footprints into
//!   their visible upper envelope; each visible face region enters the field's own support law at
//!   its covered share of the shoe. Stacked pieces cannot multiply the hull's support.
//! - **Work while held against rubble** (DERIVED from the loops): one AABB query per tank
//!   ([`RubbleQuery::near`], [`footprint_radius`]) selects its N candidates. Each side rejects N
//!   candidates against its slabs' union bounds. For L stations and P survivors this means
//!   N + L × P bounds checks, with one station dispatch when P > 0. Every slab AABB pass makes
//!   six support-map queries; only a positive-volume pass prepares the boundary triangles, once
//!   per surface in the shared snapshot. Support-map and clipping work also depend on
//!   the shape's complexity. `forces::collect_bearings` partitions the covered faces
//!   only where a face rises above the field; each visible face region keeps its own depth plane.
//!   With no nearby collider no shape is read, and field-only driving retains its force arithmetic.
//! - **Step truth**: the pass snapshots at Read (`super`), after the broad phase and before
//!   anything integrates, so it reads the poses and velocities the last step and every writer
//!   since left, and each collider's bounds as the broad phase refitted them.
//! - **Rejected**: probe rays against the colliders see only the three column lines, so a brick
//!   between them sits under the belt unseen; `track-contact.md` tells the others.

#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{borrow::Cow, sync::OnceLock};

use avian3d::prelude::{
    Collider, ColliderAabb, ComputedAngularInertia, ComputedCenterOfMass, ComputedMass,
    DefaultFriction, Forces, Friction, Position, ReadRigidBodyForces, RigidBodyDisabled, Rotation,
    Sensor, SpatialQuery,
};
use bevy::ecs::query::{QueryData, QueryFilter};
use bevy::ecs::system::SystemParam;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice, TaskPool};

use crate::cost::stages::{Stages, Work};
use crate::track::terrain::FieldSurface;

use super::forces::BeltContact;
use super::run_face::{Owners, loose};
use super::{Ask, HullMotion, StandingConstruction};

/// The spatial query, what makes a collider a surface the belt bears on, its shape and friction.
#[derive(SystemParam)]
pub(crate) struct RubbleQuery<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    field_surfaces: Query<'w, 's, (), With<FieldSurface>>,
    standing: Query<'w, 's, (), StandingConstruction>,
    pub(super) owners: Owners<'w, 's>,
    sensors: Query<'w, 's, (), With<Sensor>>,
    disabled: Query<'w, 's, (), With<RigidBodyDisabled>>,
    shapes: Query<
        'w,
        's,
        (
            &'static Collider,
            &'static Position,
            &'static Rotation,
            &'static ColliderAabb,
        ),
    >,
    frictions: Query<'w, 's, &'static Friction>,
    default_friction: Res<'w, DefaultFriction>,
}

impl RubbleQuery<'_, '_> {
    /// Whether `collider` is a surface the belt bears on (module doc). A collider with no rigid
    /// body is static to the solver, and is read as one here. A disabled body's colliders still
    /// answer spatial queries but hold nothing up: Avian gives them no contact response.
    fn supports(&self, collider: Entity) -> bool {
        let layers = self.owners.layers(collider);
        super::world_contact::solid(&layers, self.sensors.contains(collider))
            && !self.field_surfaces.contains(collider)
            && !self.disabled.contains(self.owners.body(collider))
    }

    /// The support colliders meeting the AABB of half-extent `radius` about `center`, ascending
    /// by entity, so their contacts and the force sums over them keep one order.
    pub(crate) fn near(&self, center: Vec3, radius: f32) -> Vec<Entity> {
        self.within(ColliderAabb::new(center, Vec3::splat(radius)))
    }

    /// The support colliders meeting `bounds`, ascending by entity.
    pub(crate) fn within(&self, bounds: ColliderAabb) -> Vec<Entity> {
        let mut near = Vec::new();
        self.spatial
            .aabb_intersections_with_aabb_callback(bounds, |collider| {
                if self.supports(collider) {
                    near.push(collider);
                }
                true
            });
        near.sort_unstable();
        near.dedup();
        near
    }

    /// The body of `collider` and its shape where it stands, as the room for crushed rubble reads it
    /// ([`crate::fill`]).
    pub(crate) fn standing(&self, collider: Entity) -> (Entity, crate::fill::Solid) {
        let (shape, at, turn, _) = (self.shapes.get(collider))
            .expect("a collider the spatial query found has its shape and pose");
        let body = self.owners.body(collider);
        let part = self.standing.contains(body) || self.owners.loose(collider).is_some();
        (body, crate::fill::Solid::of(shape, at.0, turn.0, part))
    }

    /// The friction avian's narrow phase gives `collider` in a pair: its own, else its body's,
    /// else [`DefaultFriction`].
    fn friction(&self, collider: Entity) -> Friction {
        self.frictions
            .get(collider)
            .or_else(|_| self.frictions.get(self.owners.body(collider)))
            .copied()
            .unwrap_or(self.default_friction.0)
    }
}

/// What a moving support's motion and response read and a hull's reaction writes.
pub(crate) type PieceData = (
    Forces,
    &'static ComputedCenterOfMass,
    &'static ComputedMass,
    &'static ComputedAngularInertia,
);

pub(crate) type PieceReadData = <PieceData as QueryData>::ReadOnly;

/// One rubble collider near the tank, as the footprint check reads it: its convex shape at its
/// world pose and bounds as the pass read them, its owning rigid body, whether that body is
/// dynamic (only a dynamic one takes an impulse), the structure whose load reading takes a fixed
/// one's reaction, and the friction its surface brings to a pair.
#[derive(Clone, Debug)]
struct Surface {
    collider: Entity,
    owner: Entity,
    shape: Collider,
    position: Vec3,
    rotation: Quat,
    aabb: ColliderAabb,
    /// Boundary triangles at the world pose the pass read.
    triangles: OnceLock<Vec<[Vec3; 3]>>,
    dynamic: bool,
    /// Of a loose body (module doc).
    loose: bool,
    friction: Friction,
    structure: Option<Entity>,
    /// The body's motion at the tick's start, dynamic or kinematic; static surfaces have none.
    motion: Option<SurfaceMotion>,
}

#[derive(Clone, Debug)]
struct SurfaceMotion {
    com: Vec3,
    linear: Vec3,
    angular: Vec3,
    /// The body's response to an impulse: 1/kg, and its world inverse inertia tensor. Zero for a
    /// kinematic body, which Avian's solver also treats as of infinite mass.
    inverse_mass: f32,
    inverse_inertia: Mat3,
}

impl SurfaceMotion {
    /// The largest speed (m/s per N·s) a unit tangent impulse at `point`, in the plane normal to
    /// `normal`, gives the surface there: the top eigenvalue of 1/m + (r×t)·I⁻¹(r×t) over the
    /// plane's tangents t, r from the centre of mass.
    fn tangent_mobility(&self, point: Vec3, normal: Vec3) -> f32 {
        let r = point - self.com;
        let (t1, t2) = normal.any_orthonormal_pair();
        let (a1, a2) = (r.cross(t1), r.cross(t2));
        let (i1, i2) = (self.inverse_inertia * a1, self.inverse_inertia * a2);
        let w11 = self.inverse_mass + a1.dot(i1);
        let w22 = self.inverse_mass + a2.dot(i2);
        let w12 = a1.dot(i2);
        (w11 + w22) / 2.0 + (((w11 - w22) / 2.0).powi(2) + w12 * w12).sqrt()
    }
}

impl Surface {
    fn triangles(shape: &Collider, position: Vec3, rotation: Quat) -> Vec<[Vec3; 3]> {
        let shape = shape.shape_scaled();
        let (vertices, indices) = if let Some(cuboid) = shape.as_cuboid() {
            cuboid.to_trimesh()
        } else if let Some(hull) = shape.as_convex_polyhedron() {
            hull.to_trimesh()
        } else {
            panic!(
                "belt support shapes are boxes or convex polyhedra; fix the collider constructor"
            );
        };
        let world: Vec<_> = vertices
            .into_iter()
            .map(|v| position + rotation * v)
            .collect();
        indices
            .into_iter()
            .map(|tri| tri.map(|i| world[i as usize]))
            .collect()
    }

    /// The shape's farthest world point along unit `dir`.
    fn support(&self, dir: Vec3) -> Vec3 {
        let map = self
            .shape
            .shape_scaled()
            .as_support_map()
            .unwrap_or_else(|| {
                panic!(
                    "rubble collider {:?} is not convex: support surfaces \
                 are convex, the shapes the belt's footprint check reads",
                    self.collider
                )
            });
        self.position + self.rotation * map.local_support_point(self.rotation.inverse() * dir)
    }
}

/// One link's slab: the volume its field probes sweep, solid across the shoe (module doc). World
/// axes: `axis` along the link from `origin` (its first pin), `lat` the hull's lateral axis,
/// `out` the link's outward normal.
pub(crate) struct Slab {
    pub(crate) origin: Vec3,
    pub(crate) axis: Vec3,
    pub(crate) lat: Vec3,
    pub(crate) out: Vec3,
    /// Link length (m).
    pub(crate) len: f32,
    /// The shoe's lateral faces as offsets along `lat` from the pin plane (m), low then high.
    pub(crate) lateral: (f32, f32),
    /// Pin line → rest outer face (m).
    pub(crate) face: f32,
    /// How far behind the rest face the probes start, and the depth they saturate at (m).
    pub(crate) reach: f32,
    /// The link's largest free travel past the rest face (m).
    pub(crate) travel: f32,
}

impl Slab {
    /// The slab's world bounds.
    pub(crate) fn aabb(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::INFINITY;
        let mut hi = Vec3::NEG_INFINITY;
        for u in [0.0, self.len] {
            for l in [self.lateral.0, self.lateral.1] {
                for t in [self.face + self.travel, self.face - self.reach] {
                    let p = self.origin + self.axis * u + self.lat * l + self.out * t;
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
        }
        (lo, hi)
    }
}

/// A convex solid's actual entry faces clipped to one belt element's envelope.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SlabOverlap {
    pub(crate) piece: usize,
    pub(crate) faces: Vec<super::world_contact::convex::ClippedFace>,
}

/// The colliders near every tank one read opens (`super::read`, or Settle's late read), read once
/// for all of them: each collider's surface and its dynamic bodies' states. Empty where no tank
/// has any near it, and for every pass that reads the field alone (the envelope calibration).
#[derive(Default)]
pub struct RubbleBodies<'a> {
    surfaces: Cow<'a, [Surface]>,
    by_collider: Cow<'a, HashMap<Entity, usize>>,
    /// Indices in gather order, restricted once per source by its AABB query.
    active: Vec<usize>,
    pub(crate) stages: Option<Stages>,
    #[cfg(test)]
    surface_checks: AtomicUsize,
}

impl RubbleBodies<'_> {
    /// Read the `near` colliders' shapes, frictions and bodies. Every dynamic body must carry the
    /// force state Avian constructs for it, readable through `bodies`.
    pub(crate) fn gather<D: QueryData<ReadOnly = PieceReadData>, F: QueryFilter>(
        rubble: &RubbleQuery,
        near: &[Entity],
        bodies: &Query<D, F>,
    ) -> Self {
        Self::gather_on_pool(rubble, near, bodies, ComputeTaskPool::get())
    }

    fn gather_on_pool<D: QueryData<ReadOnly = PieceReadData>, F: QueryFilter>(
        rubble: &RubbleQuery,
        near: &[Entity],
        bodies: &Query<D, F>,
        pool: &TaskPool,
    ) -> Self {
        // Bevy's slice map returns chunks in input order, independently of worker completion.
        let prepared = near.par_splat_map(pool, None, |_, colliders| {
            colliders
                .iter()
                .map(|&collider| {
                    let body = rubble.owners.body(collider);
                    let kind = rubble.owners.kind(body);
                    let motion = if kind.is_kinematic() || kind.is_dynamic() {
                        let (forces, com, mass, inertia) = bodies.get(body).expect(
                            "an admitted moving support body carries Avian force state its caller can read",
                        );
                        let (inverse_mass, inverse_inertia) = if kind.is_dynamic() {
                            (
                                mass.inverse(),
                                inertia.rotated(forces.rotation()).inverse().to_mat3(),
                            )
                        } else {
                            (0.0, Mat3::ZERO)
                        };
                        Some(SurfaceMotion {
                            com: forces.position() + forces.rotation() * com.0,
                            linear: forces.linear_velocity(),
                            angular: forces.angular_velocity(),
                            inverse_mass,
                            inverse_inertia,
                        })
                    } else {
                        None
                    };
                    let (shape, position, rotation, aabb) = rubble
                        .shapes
                        .get(collider)
                        .expect("a collider the spatial query returned carries its shape and pose");
                    assert!(
                        shape.shape_scaled().as_cuboid().is_some()
                            || shape.shape_scaled().as_convex_polyhedron().is_some(),
                        "belt support shapes are boxes or convex polyhedra; fix the collider constructor"
                    );
                    Surface {
                            collider,
                            owner: body,
                            shape: shape.clone(),
                            position: position.0,
                            rotation: rotation.0,
                            aabb: *aabb,
                            triangles: OnceLock::new(),
                            dynamic: kind.is_dynamic(),
                            loose: loose(rubble.owners.layers(collider)),
                            friction: rubble.friction(collider),
                            structure: rubble.standing.contains(body).then_some(body),
                            motion,
                        }
                })
                .collect::<Vec<_>>()
        });
        let mut out = Self::default();
        // Collider indices follow gather order, never task assignment.
        for surface in prepared.into_iter().flatten() {
            let index = out.surfaces.len();
            out.by_collider.to_mut().insert(surface.collider, index);
            out.surfaces.to_mut().push(surface);
            out.active.push(index);
        }
        out
    }

    /// Borrow the snapshot's common geometry and motion; only candidate membership is local.
    pub(crate) fn for_source(&self, source: Entity, near: &[Entity]) -> RubbleBodies<'_> {
        let mut selected = RubbleBodies {
            surfaces: Cow::Borrowed(&self.surfaces),
            by_collider: Cow::Borrowed(&self.by_collider),
            stages: self.stages.clone(),
            ..Default::default()
        };
        selected.select_source(source, near);
        selected
    }

    /// Select the source's nearby colliders and exclude its own body. The shared
    /// snapshot retains all recipients for reaction sizing, but each link tests only this tank's
    /// candidates. Sorting indices preserves gather order, including for an unordered input list.
    pub(crate) fn select_source(&mut self, source: Entity, near: &[Entity]) {
        self.active.clear();
        for collider in near {
            let index = *self
                .by_collider
                .get(collider)
                .expect("a source's nearby collider belongs to the shared snapshot");
            if self.surfaces[index].owner != source {
                self.active.push(index);
            }
        }
        self.active.sort_unstable();
        self.active.dedup();
        self.count(Work::BeltCandidates, self.active.len());
    }

    pub(crate) fn count(&self, work: Work, count: usize) {
        if let Some(stages) = &self.stages {
            stages.add(work, count as u64);
        }
    }

    fn surface(&self, collider: Entity) -> &Surface {
        let index = self
            .by_collider
            .get(&collider)
            .expect("a belt collider contact belongs to the gathered footprint surfaces");
        &self.surfaces[*index]
    }

    /// Whether `collider` belongs to a gathered dynamic body.
    #[cfg(test)]
    pub(crate) fn is_dynamic(&self, collider: Entity) -> bool {
        self.surface(collider).dynamic
    }

    /// The dynamic body `collider` belongs to, `None` for a static or kinematic one. Only a
    /// collider from this snapshot may be read.
    pub(crate) fn moving_body(&self, collider: Entity) -> Option<Entity> {
        let surface = self.surface(collider);
        surface.dynamic.then_some(surface.owner)
    }

    /// The body `collider` belongs to, if it is a loose body (module doc). Only a collider from
    /// this snapshot may be read.
    pub(crate) fn loose_body(&self, collider: Entity) -> Option<Entity> {
        let surface = self.surface(collider);
        surface.loose.then_some(surface.owner)
    }

    /// The friction `collider`'s surface brings to a pair, as avian's narrow phase resolves it.
    /// Only a collider from this snapshot may be read.
    pub(crate) fn friction(&self, collider: Entity) -> Friction {
        self.surface(collider).friction
    }

    /// Whether `collider`'s body is static: it neither moves nor yields. Only a collider from this
    /// snapshot may be read.
    pub(crate) fn fixed(&self, collider: Entity) -> bool {
        self.surface(collider).motion.is_none()
    }

    /// The collider of a [`SlabOverlap::piece`].
    pub(crate) fn collider(&self, piece: usize) -> Entity {
        self.surfaces[piece].collider
    }

    /// The surface's world velocity at `point`: dynamic or kinematic motion, zero on fixed
    /// construction. Only a collider from this snapshot may be read.
    pub(crate) fn velocity_at(&self, collider: Entity, point: Vec3) -> Vec3 {
        self.surface(collider)
            .motion
            .as_ref()
            .map_or(Vec3::ZERO, |motion| {
                motion.linear + motion.angular.cross(point - motion.com)
            })
    }

    /// How far the surface at `point` yields along its contact plane: its tangent mobility
    /// (m/s per N·s), zero on fixed construction. Only a collider from this snapshot may be read.
    pub(crate) fn mobility_at(&self, collider: Entity, point: Vec3, normal: Vec3) -> f32 {
        self.surface(collider)
            .motion
            .as_ref()
            .map_or(0.0, |motion| motion.tangent_mobility(point, normal))
    }

    /// What `body`, moving as `motion`, asks of fixed structural construction through each of
    /// `contacts`: the force it presses the matter with, which the matter bounds by what it holds
    /// (`construction::breakage::bounded`). The field has no collider contact, dynamic bodies take
    /// [`reactions`], and permanent surfaces never leave.
    pub(crate) fn asks<'c>(
        &self,
        body: Entity,
        motion: HullMotion,
        contacts: impl IntoIterator<Item = &'c BeltContact>,
    ) -> Vec<Ask> {
        let mut asks = Vec::new();
        for contact in contacts {
            let Some(collider) = contact.collider else {
                continue;
            }; // Field-only support.
            let surface = self.surface(collider);
            if surface.dynamic {
                continue;
            } // Dynamic recipients take `reactions`.
            let Some(structure) = surface.structure else {
                continue;
            }; // No structural law.
            assert!(
                surface.motion.is_none(),
                "standing structural construction is fixed, never kinematic"
            );
            asks.push(Ask {
                structure,
                collider,
                body,
                motion,
                point: contact.point,
                force: -source_force(contact),
            });
        }
        asks
    }

    /// Each station's overlaps in gather order. One side owns the station batch; its union
    /// bounds reject candidates before station dispatch, without changing an individual slab.
    pub(crate) fn in_slabs(&self, slabs: &[Slab]) -> Vec<Vec<SlabOverlap>> {
        if self.active.is_empty() || slabs.is_empty() {
            return vec![Vec::new(); slabs.len()];
        }
        self.in_slabs_on_pool(slabs, ComputeTaskPool::get())
    }

    fn in_slabs_on_pool(&self, slabs: &[Slab], pool: &TaskPool) -> Vec<Vec<SlabOverlap>> {
        let prepared: Vec<_> = slabs.iter().map(|slab| (slab, slab.aabb())).collect();
        let (lo, hi) = prepared.iter().fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(lo, hi), &(_, (a, b))| (lo.min(a), hi.max(b)),
        );
        #[cfg(test)]
        self.surface_checks
            .fetch_add(self.active.len(), Ordering::Relaxed);
        let candidates: Vec<_> = self
            .active
            .iter()
            .copied()
            .filter(|&piece| {
                let aabb = self.surfaces[piece].aabb;
                !(aabb.min.cmpgt(hi) | aabb.max.cmplt(lo)).any()
            })
            .collect();
        if candidates.is_empty() {
            return vec![Vec::new(); slabs.len()]; // The side's entire envelope is clear.
        }
        self.count(Work::BeltDispatches, 1);
        self.count(Work::BeltSlabChecks, slabs.len() * candidates.len());
        // Bevy 0.20.1 ParallelSlice preserves input order across station chunks.
        prepared
            .par_splat_map(pool, None, |_, stations| {
                stations
                    .iter()
                    .map(|&(slab, bounds)| {
                        candidates
                            .iter()
                            .filter_map(|&piece| self.overlap(piece, slab, bounds))
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            })
            .into_iter()
            .flatten()
            .collect()
    }

    fn overlap(&self, piece: usize, slab: &Slab, (lo, hi): (Vec3, Vec3)) -> Option<SlabOverlap> {
        let s = &self.surfaces[piece];
        if (s.aabb.min.cmpgt(hi) | s.aabb.max.cmplt(lo)).any() {
            return None; // Candidate lies outside this contact envelope.
        }
        self.count(Work::BeltSlabAabbPasses, 1);
        let extent = |dir: Vec3| {
            (
                (s.support(-dir) - slab.origin).dot(dir),
                (s.support(dir) - slab.origin).dot(dir),
            )
        };
        let (u0, u1) = extent(slab.axis);
        let (l0, l1) = extent(slab.lat);
        let (inner, outer) = extent(slab.out);
        let u = (u0.max(0.0), u1.min(slab.len));
        let l = (l0.max(slab.lateral.0), l1.min(slab.lateral.1));
        let radial = (slab.face - slab.reach, slab.face + slab.travel);
        if u.1 <= u.0 || l.1 <= l.0 || outer <= radial.0 || inner >= radial.1 {
            return None; // No positive volume reaches the probe envelope.
        }
        let triangles = s.triangles.get_or_init(|| {
            self.count(Work::BeltBoundaryBuilds, 1);
            Surface::triangles(&s.shape, s.position, s.rotation)
        });
        let faces = super::world_contact::convex::clip_faces(triangles, slab);
        self.count(Work::BeltOverlaps, usize::from(!faces.is_empty()));
        (!faces.is_empty()).then_some(SlabOverlap { piece, faces })
    }

    #[cfg(test)]
    pub(crate) fn in_slab(&self, slab: &Slab) -> Vec<SlabOverlap> {
        self.in_slabs(std::slice::from_ref(slab))
            .pop()
            .expect("one slab has one result")
    }
}

/// The footprint's bounding sphere about the hull origin (m), DERIVED by the triangle
/// inequality: the farthest pin, the widest shoe offset, and the larger of the slab's outward
/// travel and inward probe reach. Both radial faces must fit, including a short rig with a long
/// probe reach.
pub(crate) fn footprint_radius(
    pin_radius: f32,
    column: f32,
    face: f32,
    max_travel: f32,
    reach: f32,
) -> f32 {
    pin_radius + column + (face + max_travel).abs().max((face - reach).abs())
}

/// One force a dynamic body takes from a belt over the step: `force` (N, world) at `point`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Push {
    pub(crate) body: Entity,
    pub(crate) force: Vec3,
    pub(crate) point: Vec3,
}

/// The force the belt law applied to its source through `contact` (N): the support along the
/// normal and both tangent contributions. A recipient held by its own laws takes its opposite.
pub(crate) fn source_force(contact: &BeltContact) -> Vec3 {
    contact.normal * contact.load + contact.tangential_force()
}

/// Every dynamic recipient's side of `contacts`: the whole opposite of the belt's force on it. No
/// contact is on a loose body (module doc). Forces add, so their order decides nothing.
pub(crate) fn reactions<'c>(
    bodies: &RubbleBodies,
    contacts: impl IntoIterator<Item = &'c BeltContact>,
) -> Vec<Push> {
    let pushes: Vec<Push> = contacts
        .into_iter()
        .filter_map(|contact| {
            // Field support has no recipient, and static or kinematic recipients take no force.
            let surface = bodies.surface(contact.collider?);
            surface.dynamic.then(|| Push {
                body: surface.owner,
                force: -source_force(contact),
                point: contact.point,
            })
        })
        .collect();
    bodies.count(Work::BeltDynamicContacts, pushes.len());
    pushes
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use avian3d::prelude::{
        Collider, ColliderDensity, CollisionLayers, Gravity, LayerMask, LinearVelocity, Position,
        RigidBody, Rotation, WriteRigidBodyForces,
    };
    use bevy::ecs::system::RunSystemOnce;
    use bevy::math::{Affine3A, Quat, Vec2};
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::Layer;
    use crate::construction::breakage::ChunkCollider;
    use crate::contact_transfer::StructureBody;
    use crate::substances::contact_friction;
    use crate::track::contact::forces::{
        ForceParams, GripElements, GripParams, SideInput, SideReading, SideReport, SideState,
        TravelField, read,
    };
    use crate::track::oracle::{BlockField, TerrainBlock, TerrainOracle};

    /// Fixture: one fixed tick (s).
    const DT: f32 = crate::sim_tick::SIM_STEP.dt();

    /// Avian at the owner timestep, one fixed tick per update, under `gravity`.
    fn physics_with(gravity: Vec3) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::transform::TransformPlugin,
            AssetPlugin::default(),
            crate::offline_physics(),
            crate::contact_transfer::sim_plugin,
            super::super::world_contact::plugin,
        ))
        .init_asset::<Mesh>()
        .insert_resource(Gravity(gravity))
        .insert_resource(TimeUpdateStrategy::ManualDuration(
            crate::sim_tick::SIM_STEP.timestep,
        ));
        while app.plugins_state() == bevy::app::PluginsState::Adding {
            std::thread::sleep(Duration::from_millis(1));
        }
        app.finish();
        app.cleanup();
        app
    }

    /// No gravity: a body moves only by what the test applies.
    fn physics() -> App {
        physics_with(Vec3::ZERO)
    }

    /// A loose box of `size` centred at `at`, at a brick's density (fixture data).
    fn piece_box(app: &mut App, at: Vec3, size: Vec3) -> Entity {
        app.world_mut()
            .spawn((
                Position(at),
                Rotation::default(),
                RigidBody::Dynamic,
                Collider::cuboid(size.x, size.y, size.z),
                ColliderDensity(1800.0),
            ))
            .id()
    }

    /// A 2 × 0.4 × 2 m loose piece whose top is at y = 0.4, centred at `(x, z)` (fixture data).
    fn piece(app: &mut App, x: f32, z: f32) -> Entity {
        piece_box(app, Vec3::new(x, 0.2, z), Vec3::new(2.0, 0.4, 2.0))
    }

    /// A static construction root holding one 2 × 0.6 × 2 m standing chunk whose top is at y = 0.6,
    /// centred at `(x, z)` (fixture data); returns the root and the chunk.
    fn standing_chunk(app: &mut App, x: f32, z: f32) -> (Entity, Entity) {
        let root = app
            .world_mut()
            .spawn((
                Transform::from_xyz(x, 0.3, z),
                Position(Vec3::new(x, 0.3, z)),
                RigidBody::Static,
            ))
            .id();
        let chunk = app
            .world_mut()
            .spawn((
                ChildOf(root),
                Transform::IDENTITY,
                Collider::cuboid(2.0, 0.6, 2.0),
                ChunkCollider(0),
            ))
            .id();
        (root, chunk)
    }

    /// Driving and reaction commit require the same geometry, motion and shared body slots
    /// under any worker assignment. Fixture: separate boxes, a compound dynamic body, a
    /// kinematic surface and fixed construction; pool sizes vary the preparation batches.
    #[test]
    fn support_snapshot_is_independent_of_preparation_workers() {
        use bevy::tasks::TaskPoolBuilder;
        let mut app = physics();
        let mut near: Vec<_> = (0..8)
            .map(|i| piece(&mut app, i as f32 * 3.0, 0.0))
            .collect();
        let shared = app
            .world_mut()
            .spawn((
                ChildOf(near[0]),
                Transform::from_xyz(0.0, 0.5, 0.0),
                Collider::cuboid(0.2, 0.2, 0.2),
            ))
            .id();
        let moving = piece(&mut app, 30.0, 0.0);
        app.world_mut().entity_mut(moving).insert((
            RigidBody::Kinematic,
            LinearVelocity(Vec3::new(0.2, 0.0, 0.3)),
        ));
        let (_, fixed) = standing_chunk(&mut app, 40.0, 0.0);
        // A shared owner's second collider crosses batch boundaries in the fixture order.
        near.reverse();
        near.extend([moving, fixed, shared]);
        app.update();
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let reference = RubbleBodies::gather(&rubble, &near, &bodies);
                assert_eq!(
                    reference.surface(shared).owner,
                    reference.surface(near[7]).owner
                );
                assert!(reference.surface(moving).motion.is_some());
                assert!(!reference.surface(fixed).dynamic);
                // Fixture worker counts exercise different chunk boundaries and completion orders.
                for workers in [1, 2, 4] {
                    let pool = TaskPoolBuilder::new().num_threads(workers).build();
                    let actual = RubbleBodies::gather_on_pool(&rubble, &near, &bodies, &pool);
                    let slab = Slab {
                        origin: Vec3::new(10.0, 0.3, -0.1),
                        axis: Vec3::X,
                        lat: Vec3::Z,
                        out: Vec3::NEG_Y,
                        len: 35.0,
                        lateral: (-0.2, 0.2),
                        face: 0.025,
                        reach: 0.5,
                        travel: 0.1,
                    };
                    let hits = reference.in_slab(&slab);
                    assert!(
                        hits.len() > 1,
                        "fixture must cross candidate batch boundaries"
                    );
                    assert_eq!(
                        actual.in_slabs_on_pool(std::slice::from_ref(&slab), &pool),
                        vec![hits]
                    );
                    // Fixture: disjoint station envelopes and an empty station exercise the
                    // side union and station chunk boundaries. Batching cannot change a station.
                    let stations = [0.0, 9.0, 18.0, 40.0, 100.0].map(|x| Slab {
                        origin: Vec3::new(x, 0.3, -0.1),
                        len: 1.0,
                        ..slab
                    });
                    let independent: Vec<_> =
                        stations.iter().map(|s| reference.in_slab(s)).collect();
                    assert!(independent.iter().any(Vec::is_empty));
                    assert!(independent.iter().any(|hits| !hits.is_empty()));
                    assert_eq!(actual.in_slabs_on_pool(&stations, &pool), independent);
                    assert_eq!(actual.active, reference.active);
                    assert_eq!(actual.by_collider, reference.by_collider);
                    for (a, b) in actual.surfaces.iter().zip(reference.surfaces.iter()) {
                        assert_eq!(
                            (a.collider, a.owner, a.dynamic, a.structure),
                            (b.collider, b.owner, b.dynamic, b.structure),
                        );
                        assert_eq!(
                            (a.position, a.rotation, a.aabb),
                            (b.position, b.rotation, b.aabb)
                        );
                        assert_eq!(a.triangles, b.triangles);
                        assert_eq!(a.friction, b.friction);
                        let motion = |m: &SurfaceMotion| (m.com, m.linear, m.angular);
                        assert_eq!(a.motion.as_ref().map(motion), b.motion.as_ref().map(motion));
                    }
                }
                println!(
                    "MEASURED identical support snapshots with 1, 2 and 4 preparation workers"
                );
            })
            .unwrap();
    }

    /// Flat terrain field, top face at y = 0.
    fn ground() -> BlockField {
        BlockField::new(vec![TerrainBlock::new(
            Vec3::new(0.0, -0.5, 0.0),
            Quat::IDENTITY,
            Vec3::new(200.0, 1.0, 200.0),
        )])
    }

    /// Both adapters must read the same planar surface and material. Their pressure quadratures
    /// differ: grid columns sample a plane; solids integrate exact footprint coverage.
    /// Fixture: tangent translation and normal closing on the same finite ramp.
    #[test]
    fn grid_and_convex_adapters_read_the_same_surface_and_material() {
        use crate::ground_field::{ContactGround, GroundField};
        use crate::terrain_grid::{HeightGrid, TerrainExtent};
        let mut app = physics();
        let height = |x: f32, z: f32| 0.2 + 0.03 * x + 0.02 * z;
        let mut vertices = Vec::new();
        for x in [-2.0, 2.0] {
            for z in [-2.0, 2.0] {
                vertices.extend([Vec3::new(x, height(x, z), z), Vec3::new(x, -1.0, z)]);
            }
        }
        let solid = app
            .world_mut()
            .spawn((
                Transform::IDENTITY,
                Collider::convex_hull(&vertices).expect("fixture ramp is a finite convex prism"),
                contact_friction(0.7),
            ))
            .id();
        app.update();
        app.world_mut().run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
            let pieces = RubbleBodies::gather(&rubble, &[solid], &bodies);
            let grip = pad_grip(contact_friction(0.8));
            let ground = ContactGround {
                grip: grip.pair(pieces.friction(solid)),
                rolling_resistance: super::super::forces::rigid_rolling_resistance(),
                elastic_length_m: 0.0, // The solid's: it stores no shear of its own.
            };
            let pose = Affine3A::from_translation(Vec3::Y * 0.1);
            let tangent = Vec3::new(0.4, 0.03 * 0.4 + 0.02 * 0.3, 0.3);
            let run = |field: &BlockField, pieces: &RubbleBodies, velocity: Vec3| pad_pass_gripping(
                grip, field, pieces, pose, SideState { speed: 0.6, ..default() },
                velocity, &mut GripElements::for_stations(30, 3),
            );
            let empty = BlockField::default();
            let totals = |report: &SideReport| {
                let mut force = Vec3::ZERO;
                let mut torque = Vec3::ZERO;
                for app in &report.apps {
                    force += app.force;
                    torque += app.point.cross(app.force);
                }
                (force, torque, report.contacts.iter().map(|c| c.load).sum::<f32>())
            };
            for (size, velocity) in [(2, tangent), (3, tangent), (5, tangent), (9, tangent), (2, Vec3::new(0.4, -0.2, 0.3))] {
                let reference = run(&empty, &pieces, velocity);
                assert!(!reference.contacts.is_empty());
                assert!(reference.contacts.iter().all(|c| c.collider == Some(solid)));
                let (force, torque, load) = totals(&reference);
                let mut samples = Vec::new();
                for j in 0..size {
                    for i in 0..size {
                        samples.push(height(-2.0 + 4.0 * i as f32 / (size - 1) as f32,
                                            -2.0 + 4.0 * j as f32 / (size - 1) as f32));
                    }
                }
                let grid = HeightGrid::new(samples.into(), size, TerrainExtent {
                    world_size_m: 4.0, height_offset_m: -1.0, height_span_m: 2.0,
                });
                let field = BlockField::default().with_height(Some(grid))
                    .with_ground(Some(GroundField::uniform(ground)));
                let report = run(&field, &RubbleBodies::default(), velocity);
                assert!(!report.contacts.is_empty());
                let expected_normal = Vec3::new(-0.03, 1.0, -0.02).normalize();
                for contact in &report.contacts {
                    assert_eq!(contact.collider, None);
                    assert!((contact.normal - expected_normal).length() < 1e-5);
                    assert!((contact.point.y - height(contact.point.x, contact.point.z)).abs() < 1e-5);
                    assert_eq!(contact.mu, ground.grip);
                }
                let (f, t, l) = totals(&report);
                for contact in &reference.contacts {
                    assert!((contact.normal - expected_normal).length() < 1e-5);
                    assert!((contact.point.y - height(contact.point.x, contact.point.z)).abs() < 1e-5);
                    assert_eq!(contact.mu, ground.grip);
                }
                let both = totals(&run(&field, &pieces, velocity));
                println!("MEASURED grid/convex quadrature {size}, velocity {velocity}: force delta {} N, torque delta {} N m, load delta {} N; combined force delta {} N, torque delta {} N m",
                    (f-force).length(), (t-torque).length(), l-load, (both.0-force).length(), (both.1-torque).length());
            }
        }).unwrap();
    }

    /// A BODY'S LAYER, NEVER ITS MASS, DECIDES WHO TAKES THE REACTION (module doc). The sampled
    /// support reads a body on the run's layer at 16 kg as at 2.9 t and names it, for the belt's
    /// face to carry (`super::super::run_face`); a dynamic one on another layer is no loose body
    /// and takes the whole opposite of the belt's force, grip and rolling included. A mutant that
    /// hides a debris-layer body from [`RubbleQuery::near`], gates on mass, or clamps or drops a
    /// part of the hull's reaction fails here. FIXTURE DATA: boxes at brick density, a contact on
    /// the hull pressing 100 N with 8 N grip and 6 N rolling.
    #[test]
    fn a_loose_body_is_the_faces_and_a_hull_takes_the_whole_reaction() {
        let mut app = physics();
        let light = piece_box(&mut app, Vec3::new(0.0, 0.1, 0.0), Vec3::splat(0.2));
        let heavy = piece_box(&mut app, Vec3::new(4.0, 0.5, 0.0), Vec3::new(2.0, 0.8, 1.0));
        for piece in [light, heavy] {
            app.world_mut().entity_mut(piece).insert((
                crate::construction::breakage::piece_layers(),
                crate::debris::DebrisPiece,
            ));
        }
        let hull = piece_box(&mut app, Vec3::new(8.0, 0.5, 0.0), Vec3::ONE);
        app.update();
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                // Fixture: a box enclosing every body.
                let near = rubble.near(Vec3::new(4.0, 0.5, 0.0), 6.0);
                for body in [light, heavy, hull] {
                    assert!(near.contains(&body), "the sampled support misses {body:?}");
                }
                let gathered = RubbleBodies::gather(&rubble, &near, &bodies);
                assert_eq!(gathered.loose_body(light), Some(light));
                assert_eq!(gathered.loose_body(heavy), Some(heavy));
                assert_eq!(gathered.loose_body(hull), None);
                let at = Vec3::new(8.0, 1.0, 0.0);
                let contact = BeltContact {
                    traction: Vec3::X * 8.0,
                    rolling_force: Vec3::Z * 6.0,
                    ..BeltContact::pressing(at, Vec3::Y, Some(hull), 100.0)
                };
                let pushes = reactions(&gathered, [&contact]);
                assert_eq!(pushes.len(), 1);
                assert_eq!(pushes[0].body, hull);
                let expected = -(Vec3::Y * 100.0 + contact.tangential_force());
                assert!(pushes[0].force.distance(expected) < 1e-4);
            })
            .expect("the gathered bodies are read");
    }

    /// A DYNAMIC BODY SUPPORTS THE BELT BY ITS PHYSICS, NEVER BY WHAT IT IS. An unmarked loose
    /// body is a surface; a sensor and a collider whose filters exclude the hull (an armour
    /// volume's) are not. A mutant that restores a marker gate or drops the layer or sensor test
    /// fails here; self-support is the pass-time identity rule, which the driving adapter's
    /// stacked-hull and lone-hull tests pin. FIXTURE DATA: three 1 m boxes about the origin.
    #[test]
    fn a_dynamic_body_supports_by_its_physics() {
        let mut app = physics();
        let size = Vec3::ONE;
        let plain = piece_box(&mut app, Vec3::new(-1.5, 0.5, 0.0), size);
        let sensor = piece_box(&mut app, Vec3::new(1.5, 0.5, 0.0), size);
        app.world_mut().entity_mut(sensor).insert(Sensor);
        let volume = piece_box(&mut app, Vec3::new(0.0, 0.5, 1.5), size);
        app.world_mut()
            .entity_mut(volume)
            .insert(CollisionLayers::new([Layer::Armor], LayerMask::NONE));
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let near = rubble.near(Vec3::ZERO, 4.0);
                assert!(near.contains(&plain));
                assert!(!near.contains(&sensor) && !near.contains(&volume));
                let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                let gathered: Vec<_> = pieces.surfaces.iter().map(|s| s.collider).collect();
                assert_eq!(gathered, vec![plain]);
                assert!(pieces.is_dynamic(plain));
            })
            .unwrap();
    }

    /// Support admission must not turn a malformed dynamic body into empty ground. The driving
    /// adapter relies on every admitted recipient carrying its spawn-established force state.
    #[test]
    #[should_panic(expected = "an admitted moving support body carries Avian force state")]
    fn an_admitted_dynamic_body_with_missing_force_state_is_a_bug() {
        let mut app = physics();
        let body = piece(&mut app, 0.0, 0.0);
        app.update();
        app.world_mut()
            .entity_mut(body)
            .remove::<ComputedCenterOfMass>();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                RubbleBodies::gather(&rubble, &[body], &bodies);
            })
            .unwrap();
    }

    /// The world interface must deliver load on unmarked static geometry, including a map-edge
    /// wall. Self-owned children, sensors and query volumes cannot contribute a patch.
    #[test]
    fn unmarked_solids_carry_load_without_admitting_self_or_observations() {
        let mut app = physics_with(Vec3::ZERO);
        // Fixture: coincident static boxes under a calibration pad, no gameplay-kind markers.
        let solid = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 0.2, 0.0),
                Collider::cuboid(2.0, 0.4, 2.0),
            ))
            .id();
        let owner = app
            .world_mut()
            .spawn((Transform::IDENTITY, RigidBody::Static))
            .id();
        let own = app
            .world_mut()
            .spawn((
                ChildOf(owner),
                Transform::from_xyz(0.0, 0.2, 0.0),
                Collider::cuboid(2.0, 0.4, 2.0),
            ))
            .id();
        let sensor = app
            .world_mut()
            .spawn((Transform::IDENTITY, Collider::cuboid(2.0, 0.4, 2.0), Sensor))
            .id();
        let query = app
            .world_mut()
            .spawn((
                Transform::IDENTITY,
                Collider::cuboid(2.0, 0.4, 2.0),
                CollisionLayers::new([Layer::Armor], LayerMask::NONE),
            ))
            .id();
        app.update();
        app.update();
        app.world_mut()
            .run_system_once(move |world: RubbleQuery, bodies: Query<PieceData>| {
                let near = world.near(Vec3::ZERO, 4.0);
                assert!(near.contains(&solid) && near.contains(&own));
                assert!(!near.contains(&sensor) && !near.contains(&query));
                let snapshot = RubbleBodies::gather(&world, &near, &bodies);
                let selected = snapshot.for_source(owner, &near);
                let report = flat_pass(&selected);
                assert!(
                    report
                        .contacts
                        .iter()
                        .any(|c| c.collider == Some(solid) && c.load > 0.0),
                    "a compatible unmarked solid must carry belt load"
                );
                assert!(
                    report.contacts.iter().all(|c| c.collider != Some(own)
                        && c.collider != Some(sensor)
                        && c.collider != Some(query)),
                    "self and observations cannot enter the mechanical law"
                );
            })
            .unwrap();
    }

    /// Fixed construction supports the belt, and what the belt takes from it is asked whole: the
    /// contact law bounds an ask by what its matter holds, so a share asked short would leave the
    /// tank standing on matter that gave. Subdividing the footprint must not multiply it.
    /// FIXTURE DATA: a surface topped at 0.6 m and a small source body clear above it.
    fn fixed_surface_reaction(shape: Collider, closing: f32) {
        let mut app = physics();
        let root = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, 0.3, 0.0),
                RigidBody::Static,
                StructureBody,
            ))
            .id();
        let collider = app
            .world_mut()
            .spawn((ChildOf(root), Transform::IDENTITY, shape))
            .id();
        let source = piece_box(&mut app, Vec3::Y * 1.5, Vec3::splat(0.2));
        app.world_mut()
            .entity_mut(source)
            .insert(LinearVelocity(Vec3::NEG_Y * closing));
        app.update();
        app.update();
        let (expected, before, mass) = app
            .world_mut()
            .run_system_once(
                move |rubble: RubbleQuery,
                      mut bodies: Query<PieceData>,
                      masses: Query<&avian3d::prelude::ComputedMass>| {
                    let near = rubble.near(Vec3::ZERO, 4.0);
                    assert!(
                        near.contains(&collider),
                        "unmarked fixed geometry must carry the belt"
                    );
                    let mut pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                    pieces.select_source(source, &near);
                    let (mut forces, com, ..) = bodies.get_mut(source).unwrap();
                    let mass = masses.get(source).unwrap();
                    let before = forces.linear_velocity();
                    let motion = HullMotion {
                        centre: forces.position() + forces.rotation() * com.0,
                        linear: before,
                        angular: forces.angular_velocity(),
                    };
                    let report = pad_pass(
                        &ground(),
                        &pieces,
                        Affine3A::from_translation(Vec3::Y * 0.6),
                        SideState::default(),
                        before,
                        &mut GripElements::for_stations(30, 3),
                    );
                    let expected: Vec3 = report.apps.iter().map(|app| app.force).sum();
                    assert!(expected.y > 0.0, "the surface must support the belt");
                    let asks = pieces.asks(source, motion, &report.contacts);
                    for app in report.apps {
                        forces.apply_force_at_point(app.force, app.point);
                    }
                    assert!(asks.len() > 1, "the footprint asks for each of its patches");
                    for ask in &asks {
                        assert_eq!(
                            (ask.structure, ask.collider, ask.body, ask.motion),
                            (root, collider, source, motion)
                        );
                    }
                    let sum: Vec3 = asks.iter().map(|ask| ask.force).sum();
                    assert!((sum + expected).length() < 1e-4 * expected.length());
                    (expected, before, mass.value())
                },
            )
            .unwrap();
        app.update();
        let impulse = expected * crate::sim_tick::SIM_STEP.dt();
        let after = app.world().get::<LinearVelocity>(source).unwrap().0;
        assert!(((after - before) * mass - impulse).length() < 1e-4 * impulse.length());
    }

    #[test]
    fn a_belt_on_a_wall_asks_for_the_force_it_takes() {
        for closing in [0.0, 1.0] {
            fixed_surface_reaction(Collider::cuboid(2.0, 0.6, 2.0), closing);
        }
    }

    /// A convex frustum supports the belt as a box does.
    /// Fixture: two twelve-point rings, radii 0.4/0.35 m, separated by 0.6 m.
    #[test]
    fn a_convex_frustum_carries_the_belt() {
        let ring = |radius: f32, y: f32| {
            (0..12).map(move |k| {
                let angle = k as f32 * std::f32::consts::TAU / 12.0;
                Vec3::new(radius * angle.cos(), y, radius * angle.sin())
            })
        };
        let points: Vec<Vec3> = ring(0.4, -0.3).chain(ring(0.35, 0.3)).collect();
        let trunk = Collider::convex_hull(&points).expect("two rings at distinct heights");
        fixed_surface_reaction(trunk, 0.0);
    }

    /// Field-backed geometry is supported once, regardless of its collider representation.
    /// Restoring collider admission for field blocks would add contacts and change the grip pair.
    #[test]
    fn field_geometry_is_never_counted_again_as_a_collider() {
        let reference = bits(&flat_pass(&RubbleBodies::default()));
        let mut app = physics();
        let field = app
            .world_mut()
            .spawn((
                Transform::from_xyz(0.0, -0.5, 0.0),
                RigidBody::Static,
                Collider::cuboid(200.0, 1.0, 200.0),
                FieldSurface,
            ))
            .id();
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let near = rubble.near(Vec3::ZERO, 4.0);
                assert!(
                    !near.contains(&field),
                    "the analytic field owns this surface"
                );
                let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                assert_eq!(bits(&flat_pass(&pieces)), reference);
            })
            .unwrap();
    }

    /// Kinematic motion supplies relative slip, while its imposed velocity takes no impulse.
    /// Treating every non-dynamic surface as motionless would make conveyors grip incorrectly.
    #[test]
    fn a_kinematic_surface_carries_its_motion_without_taking_a_dynamic_reaction() {
        let mut app = physics();
        let body = piece_box(&mut app, Vec3::Y * 0.2, Vec3::new(0.4, 0.4, 4.0));
        app.world_mut()
            .entity_mut(body)
            .insert(RigidBody::Kinematic);
        app.update();
        let velocity = Vec3::new(0.0, 0.0, -0.3);
        app.world_mut().get_mut::<LinearVelocity>(body).unwrap().0 = velocity;
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let pieces = RubbleBodies::gather(&rubble, &[body], &bodies);
                assert_eq!(pieces.velocity_at(body, Vec3::ZERO), velocity);
                assert!(!pieces.is_dynamic(body));
                let report = pad_pass(
                    &ground(),
                    &pieces,
                    Affine3A::from_translation(Vec3::Y * 0.4),
                    SideState {
                        speed: 0.4,
                        ..default()
                    },
                    velocity,
                    &mut GripElements::for_stations(30, 3),
                );
                assert!(report.contacts.iter().any(|c| c.collider == Some(body)));
                for contact in report
                    .contacts
                    .iter()
                    .filter(|c| c.collider == Some(body) && c.normal.y > 0.99)
                {
                    assert!((contact.slip - 0.4).abs() < 1e-5);
                }
                assert!(reactions(&pieces, &report.contacts).is_empty());
            })
            .unwrap();
    }

    /// STATIC CONSTRUCTION IS A SUPPORT SURFACE TOO, AND EMPTY CONVEX CORNERS ARE NOT.
    /// The footprint reader must classify geometry, not rigid-body kind or world AABB overlap.
    /// FIXTURE DATA: a narrow slab beside the corner of a yawed box and below a standing chunk.
    #[test]
    fn the_shape_check_reads_static_construction_and_rejects_empty_corners() {
        let mut app = physics();
        let (_, chunk) = standing_chunk(&mut app, 0.0, 0.0);
        let corner = piece_box(&mut app, Vec3::new(3.0, 0.2, 0.0), Vec3::new(1.0, 0.4, 1.0));
        app.world_mut().get_mut::<Rotation>(corner).unwrap().0 =
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_4);
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let near = rubble.near(Vec3::ZERO, 5.0);
                let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                let mut slab = Slab {
                    origin: Vec3::new(0.0, 0.1, -0.1),
                    axis: Vec3::Z,
                    lat: Vec3::X,
                    out: Vec3::NEG_Y,
                    len: 0.2,
                    lateral: (-0.1, 0.1),
                    face: 0.0,
                    reach: 0.5,
                    travel: 0.1,
                };
                let hits = pieces.in_slab(&slab);
                assert!(hits.iter().any(|h| pieces.collider(h.piece) == chunk));
                assert!(!pieces.is_dynamic(chunk));
                slab.origin = Vec3::new(3.6, 0.1, 0.5);
                let (lo, hi) = slab.aabb();
                let surface = pieces.surface(corner);
                assert!(
                    !(surface.aabb.min.cmpgt(hi) | surface.aabb.max.cmplt(lo)).any(),
                    "fixture must exercise a world-AABB false positive"
                );
                assert!(
                    pieces.in_slab(&slab).is_empty(),
                    "empty corner counted as support"
                );
            })
            .unwrap();
    }

    /// A LONG PIECE'S REMOTE VERTEX CANNOT COMPRESS AN ANGLED LINK. The hull relies on depth
    /// being constrained to the actual footprint, not a shape-wide support point. A flat top
    /// below this inclined footprint has the same local intrusion at either fixture length.
    /// FIXTURE DATA: unit tangent (0, 0.6, 0.8), top y = 0.1 m, face offset 0.025 m.
    #[test]
    fn support_depth_is_clipped_to_the_footprint_before_it_is_read() {
        let mut app = physics();
        let short = piece_box(
            &mut app,
            Vec3::new(0.0, 0.05, 0.0),
            Vec3::new(0.4, 0.1, 4.0),
        );
        let long = piece_box(
            &mut app,
            Vec3::new(10.0, 0.05, 0.0),
            Vec3::new(0.4, 0.1, 400.0),
        );
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let pieces = RubbleBodies::gather(&rubble, &[short, long], &bodies);
                let mut slab = Slab {
                    origin: Vec3::Y * 0.1,
                    axis: Vec3::new(0.0, 0.6, 0.8),
                    lat: Vec3::X,
                    out: Vec3::new(0.0, -0.8, 0.6),
                    len: 0.2,
                    lateral: (-0.1, 0.1),
                    face: 0.025,
                    reach: 0.5,
                    travel: 0.1,
                };
                let depth = |hits: Vec<SlabOverlap>| {
                    hits.iter()
                        .flat_map(|h| &h.faces)
                        .flat_map(|f| f.polygon.iter().map(|p| f.depth.dot(*p)))
                        .fold(f32::NEG_INFINITY, f32::max)
                };
                let short_depth = depth(pieces.in_slab(&slab));
                slab.origin.x = 10.0;
                let long_depth = depth(pieces.in_slab(&slab));
                assert!(
                    (short_depth - 0.025).abs() < 1e-5,
                    "local depth {short_depth}"
                );
                assert!(
                    (long_depth - short_depth).abs() < 1e-5,
                    "remote geometry changed depth {short_depth} -> {long_depth}"
                );
            })
            .unwrap();
    }

    /// The saturated grip coefficient of every contact in `report` (`|f_lat| / load_elastic`, the
    /// pad sliding sideways from zero strain), and the contacts' summed lateral grip (N).
    fn sliding_grip(report: &SideReport) -> (Vec<f32>, f32) {
        assert!(
            !report.contacts.is_empty(),
            "the sliding pad touched nothing"
        );
        let mus = report
            .contacts
            .iter()
            .map(|c| c.f_lat.abs() / c.load_elastic)
            .collect();
        (mus, report.contacts.iter().map(|c| c.f_lat.abs()).sum())
    }

    /// Solid recipients retain track/material pair grip in both belt and recipient reactions.
    /// Fixture: a 0.7 track sliding sideways over a 0.3 piece of the pad's 30 t, a hull's weight
    /// like the channel's dynamic recipients, so the step floor's recipient term leaves one tick
    /// of slide past the elastic length; ground grip has its own witness.
    #[test]
    fn the_belt_grips_solid_recipients_by_the_material_pair() {
        let track = contact_friction(0.7);
        let slide = Vec3::new(5.0, 0.0, 0.0);
        let row = 0.3;
        let mut app = physics();
        let size = Vec3::new(0.4, 0.1, 2.4);
        let hull_mass = 2.0 * pad_grip(track).side_weight / crate::track::derive::G;
        app.world_mut().spawn((
            Position(Vec3::new(0.0, 0.05, 0.0)),
            Rotation::default(),
            RigidBody::Dynamic,
            Collider::cuboid(size.x, size.y, size.z),
            ColliderDensity(hull_mass / (size.x * size.y * size.z)),
            contact_friction(row),
        ));
        app.update();
        let grip = pad_grip(track);
        let (report, mus, pushes) = app
            .world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let near = rubble.near(Vec3::new(0.0, 0.1, 0.0), 3.0);
                let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                let report = pad_pass_gripping(
                    grip,
                    &ground(),
                    &pieces,
                    Affine3A::from_translation(Vec3::new(0.0, 0.1, 0.0)),
                    SideState::default(),
                    slide,
                    &mut GripElements::for_stations(30, 3),
                );
                let pushes = reactions(&pieces, &report.contacts);
                let mus = report.contacts.iter().map(|c| c.mu).collect::<Vec<_>>();
                (sliding_grip(&report), mus, pushes)
            })
            .expect("the piece pass runs");
        let pair = grip.pair(contact_friction(row));
        for mu in report.0.iter().chain(&mus) {
            assert!(
                (mu - pair).abs() < 1e-4 * pair,
                "grip {mu} on the piece, pair {pair}"
            );
        }
        assert!(!pushes.is_empty(), "the sliding pad dragged nothing");
    }

    /// A PATCH SET ASIDE LIES UNDER THE HULL WHERE ITS BODY DOES. The belt's face weighs it against
    /// its rows by their places in the hull's frame (`super::super::run_face`), so one left in the
    /// world's frame, or with its axes exchanged, would press the piece at one end. FIXTURE DATA: a
    /// pad off the origin and turned over a piece under its rear half, wider than the shoe on one
    /// side alone.
    #[test]
    fn a_patch_set_aside_keeps_its_place_under_the_hull() {
        let hull = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(2.1),
            Vec3::new(12.0, 0.1, -7.0),
        );
        let (from, to) = (Vec3::new(0.0, -0.1, 0.25), Vec3::new(0.6, 0.0, 0.95));
        let middle = hull.transform_point3((from + to) / 2.0);
        let mut app = physics();
        let piece = piece_box(&mut app, middle, to - from);
        app.world_mut().get_mut::<Rotation>(piece).unwrap().0 = Quat::from_rotation_y(2.1);
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let near = rubble.near(middle, 3.0);
                let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                let grip = pad_grip(contact_friction(0.9));
                let aside = pad_reading(grip, &ground(), &pieces, hull, SideState::default())
                    .set_aside(Some, |_| Vec3::ZERO);
                assert!(
                    aside.iter().any(|patch| patch.load > 0.0),
                    "fixture: the pad bears on the piece"
                );
                for patch in &aside {
                    assert_eq!(patch.body, piece);
                    let place = patch.place;
                    // Resolution: f32 round-off at the pad's distance from the origin.
                    assert!(
                        place.cmpge(from.xz() - 1e-4).all() && place.cmple(to.xz() + 1e-4).all(),
                        "a patch at {place} is not over the piece, {from} to {to}"
                    );
                }
            })
            .unwrap();
    }

    /// ONE LAW LOADS WHAT THE SUPPORT KEEPS AND WHAT IT SETS ASIDE, spring and damper: a hull that
    /// comes down on rubble is damped as it is on the ground. Mutant: the closing speed left out of
    /// the load on a loose body. FIXTURE DATA: a pad over one piece, driven down into it.
    #[test]
    fn a_patch_set_aside_is_loaded_as_a_kept_one() {
        let hull = Affine3A::from_translation(Vec3::Y);
        let size = Vec3::new(1.0, 0.1, 1.0);
        let mut app = physics();
        piece_box(&mut app, Vec3::Y * (1.0 - size.y / 2.0), size);
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let near = rubble.near(hull.translation.into(), 3.0);
                let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                let load = |loose: fn(Entity) -> Option<Entity>, closing: f32| {
                    let vel = |_: Vec3| Vec3::NEG_Y * closing;
                    let mut reading = pad_reading(
                        pad_grip(contact_friction(0.9)),
                        &ground(),
                        &pieces,
                        hull,
                        SideState::default(),
                    );
                    let aside = reading.set_aside(loose, vel);
                    let kept = reading.settle(DT, vel, &mut GripElements::for_stations(30, 3));
                    [
                        aside.iter().map(|patch| patch.load).sum::<f32>(),
                        kept.contacts.iter().map(|contact| contact.load).sum(),
                    ]
                };
                let (still, closing) = (load(|_| None, 0.0)[1], load(|_| None, 0.05));
                assert!(
                    closing[0] == 0.0 && closing[1] > still && still > 0.0,
                    "fixture: the pad bears {still} N on the kept piece, {closing:?} N closing"
                );
                assert_eq!(
                    load(Some, 0.05),
                    [closing[1], 0.0],
                    "the same piece set aside is loaded otherwise"
                );
            })
            .unwrap();
    }

    /// WHAT THE SUPPORT KEEPS LIFTS THE BELT, AND WHAT IT SETS ASIDE DOES NOT. A loose body beside
    /// taller standing matter meets the run where that matter holds the belt (`run_face`'s row
    /// starts); lifted by the loose body itself, the belt would stand clear of it and carry
    /// nothing. Mutants: the lift never raised; raised by every patch. FIXTURE DATA: a pad over one
    /// piece, kept, then set aside.
    #[test]
    fn a_link_is_lifted_by_the_matter_the_support_keeps() {
        let deep = 0.004;
        let hull = Affine3A::from_translation(Vec3::Y);
        // The pad's face stands 5 mm under the hull's origin ([`pad_reading`]).
        let top = hull.translation.y - 0.005 + deep;
        let size = Vec3::new(1.0, 0.1, 1.0);
        let mut app = physics();
        piece_box(&mut app, Vec3::Y * (top - size.y / 2.0), size);
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let near = rubble.near(hull.translation.into(), 3.0);
                let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                let lift = |loose: fn(Entity) -> Option<Entity>| {
                    let mut reading = pad_reading(
                        pad_grip(contact_friction(0.9)),
                        &ground(),
                        &pieces,
                        hull,
                        SideState::default(),
                    );
                    reading.set_aside(loose, |_| Vec3::ZERO);
                    (reading.rise().iter().map(|link| link.lift)).fold(0.0, f32::max)
                };
                let kept = lift(|_| None);
                // Resolution: f32 round-off of the pad's own metres.
                assert!(
                    (kept - deep).abs() < 1e-5,
                    "lifted {kept} m by matter {deep} m deep"
                );
                assert_eq!(lift(Some), 0.0, "a loose body lifts the belt off itself");
            })
            .unwrap();
    }

    /// The fixture pad's grip: `track` on a 0.9 field, at a 30 t vehicle's side weight (fixture
    /// data).
    fn pad_grip(track: Friction) -> GripParams {
        GripParams {
            track,
            nominal_pressure_kpa: super::super::forces::rolling_reference_kpa(),
            side_weight: 30_000.0 * 9.81 / 2.0,
            belt_weight: 1_000.0 * 9.81,
            hull_coupling: 1.0, // Fixture point-mass hull.
        }
    }

    /// [`pad_pass_gripping`] with a 0.9 track on the 0.9 field (fixture data).
    fn pad_pass<O: TerrainOracle>(
        oracle: &O,
        pieces: &RubbleBodies,
        affine: Affine3A,
        state: SideState,
        vel: Vec3,
        elements: &mut GripElements,
    ) -> SideReport {
        let grip = pad_grip(contact_friction(0.9));
        pad_pass_gripping(grip, oracle, pieces, affine, state, vel, elements)
    }

    /// One contact pass of a fixture pad ([`pad_reading`]) gripping by `grip`.
    fn pad_pass_gripping<O: TerrainOracle>(
        grip: GripParams,
        oracle: &O,
        pieces: &RubbleBodies,
        affine: Affine3A,
        state: SideState,
        vel: Vec3,
        elements: &mut GripElements,
    ) -> SideReport {
        pad_reading(grip, oracle, pieces, affine, state).settle(DT, |_| vel, elements)
    }

    /// A fixture pad's reading: two metres of flat belt along the hull with its complete shoe
    /// footprint and no suspension travel. The tall return run leaves the piece tests clear of its
    /// inward probe origins.
    fn pad_reading<O: TerrainOracle>(
        grip: GripParams,
        oracle: &O,
        pieces: &RubbleBodies,
        affine: Affine3A,
        state: SideState,
    ) -> SideReading {
        let travel = 0.01; // Fixture spring travel (m).
        let loop_pts = [
            Vec2::new(-1.0, 0.02 + travel),
            Vec2::new(1.0, 0.02 + travel),
            Vec2::new(1.0, 1.02 + travel),
            Vec2::new(-1.0, 1.02 + travel),
            Vec2::new(-1.0, 0.02 + travel),
        ];
        let input = SideInput {
            loop_pts: &loop_pts,
            count: 30,
            plane_x: 0.0,
            columns: [(-0.1, 0.25), (0.0, 0.5), (0.1, 0.25)].into(),
            travel: TravelField {
                knots: &[(0.0, travel)],
            },
        };
        let params = ForceParams {
            face_offset: 0.025,
            free_travel: 0.0,
            support_stiffness_per_m: 2.0e6,
            support_damping_per_m: 1.0e5,
            engage_depth: 0.002,
            probe_reach: crate::track::contact::forces::PROBE_REACH,

            grip: Some(grip),
        };
        read(&input, state, affine, &params, oracle, pieces)
    }

    /// The fixture pad just into flat ground, driving and sliding.
    fn flat_pass(pieces: &RubbleBodies) -> SideReport {
        pad_pass(
            &ground(),
            pieces,
            Affine3A::IDENTITY,
            SideState {
                speed: 0.4,
                phase: 0.0,
                grip: Vec2::ZERO,
            },
            Vec3::new(0.0, -0.01, 0.3),
            &mut GripElements::for_stations(30, 3),
        )
    }

    /// The normal damper must spend no work on motion tangent to the supporting solid. The
    /// hull and drivetrain rely on this even when the belt element is inclined. Fixture: broad
    /// level solid, inclined pad, and opposite tangential velocities, with no vertical motion.
    #[test]
    fn inclined_belt_over_level_solid_has_no_fictitious_normal_damping() {
        let mut app = physics();
        piece_box(&mut app, Vec3::Y * 0.1, Vec3::new(4.0, 0.2, 4.0));
        app.update();
        app.world_mut().run_system_once(|rubble: RubbleQuery, bodies: Query<PieceData>| {
            let near = rubble.near(Vec3::ZERO, 4.0);
            let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
            for pitch in [-15.0_f32, 15.0] {
                let mut loads = Vec::new();
                for speed in [-3.0, 0.0, 3.0] {
                    let report = pad_pass(
                        &ground(), &pieces,
                        Affine3A::from_rotation_translation(Quat::from_rotation_x(pitch.to_radians()), Vec3::Y * 0.1),
                        SideState::default(), Vec3::Z * speed, &mut GripElements::for_stations(30, 3),
                    );
                    let contacts: Vec<_> = report.contacts.iter().filter(|c| c.collider.is_some()).collect();
                    assert!(!contacts.is_empty());
                    for c in &contacts {
                        assert!((c.normal - Vec3::Y).length() < 1e-6);
                        assert!((c.load - c.load_elastic).abs() < c.load_elastic * 1e-6,
                            "tangential motion entered normal damping: {} vs {}", c.load, c.load_elastic);
                        assert!((c.point.y - 0.2).abs() < 1e-5, "centroid left supporting plane");
                    }
                    loads.push(contacts.iter().map(|c| c.load).sum::<f32>());
                }
                assert_eq!(loads[0], loads[1]);
                assert_eq!(loads[1], loads[2]);
                println!("MEASURED pitch {pitch} deg: normal load {} N, tangential-speed normal damping 0 N", loads[1]);
            }
        }).unwrap();
    }

    /// A PIECE BETWEEN EVERY PROBE LINE STILL CARRIES ITS TRUE WIDTH'S SHARE, WHILE A PIECE
    /// BESIDE THE SHOE CARRIES NOTHING. Driving over small rubble relies on coverage independent
    /// of the lateral sample columns; widening a hit to the whole column also fails this test.
    /// FIXTURE DATA: shoe width 0.2 m, narrow piece width 0.02 m, centred 0.04 m off the pin plane.
    #[test]
    fn support_reads_the_whole_footprint_and_only_the_footprint() {
        let pass = |x, width| {
            let mut app = physics();
            piece_box(&mut app, Vec3::new(x, 0.1, 0.0), Vec3::new(width, 0.2, 4.0));
            app.update();
            app.world_mut()
                .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                    let near = rubble.near(Vec3::ZERO, 4.0);
                    let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                    let mut elements = GripElements::for_stations(30, 3);
                    let report = pad_pass(
                        &ground(),
                        &pieces,
                        Affine3A::from_translation(Vec3::Y * 0.1),
                        SideState::default(),
                        Vec3::ZERO,
                        &mut elements,
                    );
                    (
                        report
                            .contacts
                            .iter()
                            .filter(|c| c.collider.is_some())
                            .map(|c| c.load_elastic * c.normal.y)
                            .sum::<f32>(),
                        elements,
                    )
                })
                .unwrap()
        };
        let (full, _) = pass(0.0, 0.4);
        let (narrow, _) = pass(0.04, 0.02);
        let (beside, _) = pass(0.12, 0.02);
        println!(
            "MEASURED support: full {full:.3} N, between columns {narrow:.3} N, beside {beside:.3} N"
        );
        assert!(full > 0.0);
        assert!(
            (narrow / full - 0.1).abs() < 1e-5,
            "wrong footprint share: {narrow}/{full}"
        );
        assert_eq!(beside, 0.0);
    }

    /// STACKED PIECES DO NOT MULTIPLY SUPPORT, AND A SPLIT ELEMENT ADVANCES ITS GRIP ONCE.
    /// The hull and transmission rely on the deepest surface winning each area, and material
    /// strain must not depend on how many colliders partition an otherwise identical surface.
    #[test]
    fn stacked_and_partitioned_surfaces_preserve_support_and_grip() {
        let pass = |partition: bool, buried: bool, duplicate: bool| {
            let mut app = physics();
            if partition {
                for x in [-0.05, 0.05] {
                    piece_box(&mut app, Vec3::new(x, 0.1, 0.0), Vec3::new(0.1, 0.2, 4.0));
                }
            } else {
                piece_box(&mut app, Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.2, 0.2, 4.0));
            }
            if duplicate {
                piece_box(&mut app, Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.2, 0.2, 4.0));
            }
            if buried {
                piece_box(
                    &mut app,
                    Vec3::new(0.0, -0.1, 0.0),
                    Vec3::new(0.2, 0.2, 4.0),
                );
            }
            app.update();
            app.world_mut()
                .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                    let near = rubble.near(Vec3::ZERO, 4.0);
                    let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                    let mut elements = GripElements::for_stations(30, 3);
                    let report = pad_pass(
                        &ground(),
                        &pieces,
                        Affine3A::from_translation(Vec3::Y * 0.1),
                        SideState {
                            speed: 0.2,
                            ..Default::default()
                        },
                        Vec3::ZERO,
                        &mut elements,
                    );
                    (
                        report
                            .contacts
                            .iter()
                            .map(|c| c.load_elastic * c.normal.y)
                            .sum::<f32>(),
                        elements,
                    )
                })
                .unwrap()
        };
        let (load, grip) = pass(false, false, false);
        for (partition, buried, duplicate) in [
            (true, false, false),
            (false, true, false),
            (true, true, false),
            (false, false, true),
        ] {
            let (other, elements) = pass(partition, buried, duplicate);
            assert!(
                (other - load).abs() < load * 1e-5,
                "support multiplied: {load} -> {other}"
            );
            for (a, b) in grip.strain.iter().zip(elements.strain) {
                assert!(
                    (*a - b).length() < 1e-6,
                    "grip advanced per patch: {a} -> {b}"
                );
            }
        }
    }

    /// Moving support sets both slip and rolling. Driving relies on common hull/support
    /// translation producing no drag, and a moving support dragging a stationary hull.
    /// FIXTURE: support translates at twice the fade band; hull carried with it or stationary.
    #[test]
    fn the_slip_and_rolling_on_a_piece_are_measured_against_the_piece() {
        let mut app = physics();
        let carried = piece_box(&mut app, Vec3::new(0.0, 0.2, 0.0), Vec3::new(0.4, 0.4, 4.0));
        app.update();
        let piece_velocity = Vec3::NEG_Z * (2.0 * super::super::forces::ROLLING_FADE_SPEED);
        app.world_mut()
            .get_mut::<LinearVelocity>(carried)
            .unwrap()
            .0 = piece_velocity;
        for hull_velocity in [piece_velocity, Vec3::ZERO] {
            let contacts = app
                .world_mut()
                .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                    let near = rubble.near(Vec3::ZERO, 4.0);
                    let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                    pad_pass(
                        &ground(),
                        &pieces,
                        Affine3A::from_translation(Vec3::Y * 0.4),
                        SideState {
                            speed: 0.4,
                            ..Default::default()
                        },
                        hull_velocity,
                        &mut GripElements::for_stations(30, 3),
                    )
                    .contacts
                    .into_iter()
                    .filter(|c| c.collider == Some(carried) && c.normal.y > 0.99)
                    .collect::<Vec<_>>()
                })
                .unwrap();
            assert!(!contacts.is_empty());
            let relative = hull_velocity - piece_velocity;
            // Resolution: f32 contact-frame projection and force assembly.
            for contact in contacts {
                assert!((contact.slip - (0.4 + relative.z)).abs() < 1e-5);
                let expected = if relative == Vec3::ZERO {
                    Vec3::ZERO
                } else {
                    // Relative motion exceeds the owned fade band: full rigid-support drag.
                    assert!(relative.z > super::super::forces::ROLLING_FADE_SPEED);
                    Vec3::NEG_Z * super::super::forces::rigid_rolling_resistance() * contact.load
                };
                assert!(
                    (contact.rolling_force - expected).length() < contact.load * 1e-5,
                    "support-relative rolling {:?}, expected {expected:?}",
                    contact.rolling_force
                );
            }
        }
    }

    /// Grip on a dynamic recipient acts on the slip between the belt and that body's surface, and
    /// a tick of force changes it at the hull's footprint mobility plus the recipient's. A tank
    /// parked on another, or on a launched turret, relies on the step floor counting both: with
    /// the hull's alone, the pair's grip mode alternates at half the tick rate and grows.
    /// FIXTURE: the pad as a point-mass hull of the weight it carries, on a free 4 × 0.4 × 4 m
    /// slab of that mass, kicked sideways inside its elastic length. The test integrates both bodies
    /// itself; the slab's contact line yields 1/m + h²/I to a lateral push at its top face, h its
    /// half height and I = m(w² + t²)/12 its roll moment, DERIVED from the box.
    #[test]
    fn grip_on_a_free_body_settles_without_half_rate_ringing() {
        use crate::track::derive::G;
        let (width, thickness) = (4.0, 0.4);
        let at_rest = pad_pass(
            &ground(),
            &RubbleBodies::default(),
            Affine3A::IDENTITY,
            SideState::default(),
            Vec3::ZERO,
            &mut GripElements::for_stations(30, 3),
        );
        let mass = at_rest.contacts.iter().map(|c| c.load_elastic).sum::<f32>() / G;
        let grip = GripParams {
            side_weight: mass * G / 2.0,
            ..pad_grip(contact_friction(0.9))
        };
        let mut app = physics();
        let slab = app
            .world_mut()
            .spawn((
                Position(Vec3::NEG_Y * (thickness / 2.0)),
                Rotation::default(),
                RigidBody::Dynamic,
                Collider::cuboid(width, thickness, width),
                ColliderDensity(mass / (width * thickness * width)),
                contact_friction(0.9),
            ))
            .id();
        app.update();
        let computed = app.world().get::<ComputedMass>(slab).unwrap().value();
        assert!(
            (computed - mass).abs() < 1e-3 * mass,
            "the slab weighs {computed} kg"
        );
        let roll = mass * (width * width + thickness * thickness) / 12.0;
        let slab_mobility = 1.0 / mass + (thickness / 2.0).powi(2) / roll;
        let mu = grip.pair(contact_friction(0.9));
        let kick = 0.1 * (mu * G * mu * grip.step_shear_per_grip_m(DT)).sqrt();
        let (mut hull, mut under, mut history) = (kick, 0.0_f32, Vec::new());
        let mut elements = GripElements::for_stations(30, 3);
        for _ in 0..crate::sim_tick::seconds(1) {
            app.world_mut().get_mut::<LinearVelocity>(slab).unwrap().0 = Vec3::X * under;
            let carried = elements.clone();
            let (force, carried) = app
                .world_mut()
                .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                    let near = rubble.near(Vec3::ZERO, width);
                    let pieces = RubbleBodies::gather(&rubble, &near, &bodies);
                    let mut carried = carried.clone();
                    let report = pad_pass_gripping(
                        grip,
                        &BlockField::default(),
                        &pieces,
                        Affine3A::IDENTITY,
                        SideState::default(),
                        Vec3::X * hull,
                        &mut carried,
                    );
                    assert!(report.contacts.iter().all(|c| c.collider == Some(slab)));
                    let force: f32 = report.contacts.iter().map(|c| c.tangential_force().x).sum();
                    (force, carried)
                })
                .unwrap();
            elements = carried;
            hull += grip.hull_coupling * force / mass * DT;
            under -= slab_mobility * force * DT;
            history.push(hull - under);
        }
        // FIXTURE observation floor: f32 residue far below the kick is not motion.
        let moving = |v: f32| v.abs() > kick * 1e-4;
        let alternations = history
            .windows(3)
            .filter(|w| w.iter().all(|v| moving(*v)) && w[0] * w[1] < 0.0 && w[1] * w[2] < 0.0)
            .count();
        println!("MEASURED relative slip after a kick on a free slab: {history:?}");
        assert_eq!(
            alternations, 0,
            "the pair's grip mode alternates tick to tick"
        );
        assert!(
            !moving(*history.last().unwrap()),
            "the pair's grip mode does not settle"
        );
    }

    /// Every bit of a field-only report's force applications, contacts and belt reaction.
    fn bits(report: &SideReport) -> Vec<u32> {
        let mut out = Vec::new();
        for app in &report.apps {
            out.extend(app.force.to_array().map(f32::to_bits));
            out.extend(app.point.to_array().map(f32::to_bits));
            assert_eq!(app.collider, None);
        }
        for c in &report.contacts {
            out.extend(
                [
                    c.load,
                    c.load_elastic,
                    c.slip,
                    c.slip_lat,
                    c.f_long,
                    c.f_lat,
                ]
                .map(f32::to_bits),
            );
        }
        out.push(report.belt_reaction.to_bits());
        out
    }

    /// Each tank's links visit only its own candidates, in the original gather order.
    /// The server relies on other tanks' nearby construction adding no work to this footprint;
    /// support intersections and the whole snapshot used for reactions must stay identical.
    /// Fixture boxes are separated horizontally, with a small slab inside the first footprint.
    #[test]
    fn each_source_reuses_only_its_own_nearby_surfaces_without_changing_support() {
        let mut app = physics();
        let local = piece(&mut app, 0.0, 0.0);
        let remote = piece(&mut app, 50.0, 0.0);
        app.update();
        app.world_mut()
            .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                let mut pieces = RubbleBodies::gather(&rubble, &[local, remote], &bodies);
                let slab = Slab {
                    origin: Vec3::new(0.0, 0.3, -0.1),
                    axis: Vec3::Z,
                    lat: Vec3::X,
                    out: Vec3::NEG_Y,
                    len: 0.2,
                    lateral: (-0.1, 0.1),
                    face: 0.025,
                    reach: 0.5,
                    travel: 0.0,
                };
                let full = pieces.in_slab(&slab);
                assert_eq!(full.len(), 1);
                assert_eq!(pieces.surface_checks.swap(0, Ordering::Relaxed), 2);
                assert!(pieces.surface(local).triangles.get().is_some());
                assert!(
                    pieces.surface(remote).triangles.get().is_none(),
                    "coarse-query neighbours outside the side must not prepare boundary triangles"
                );
                {
                    let local_view = pieces.for_source(Entity::PLACEHOLDER, &[local]);
                    let remote_view = pieces.for_source(Entity::PLACEHOLDER, &[remote]);
                    assert_eq!(local_view.in_slab(&slab), full);
                    assert!(remote_view.in_slab(&slab).is_empty());
                    assert_eq!(
                        local_view.in_slab(&slab),
                        full,
                        "another source's selection cannot change this source's membership"
                    );
                }
                assert_eq!(pieces.in_slab(&slab), full);
                assert_eq!(
                    pieces.surface_checks.swap(0, Ordering::Relaxed),
                    2,
                    "borrowed selections leave the common snapshot's membership intact"
                );
                pieces.select_source(Entity::PLACEHOLDER, &[local]);
                assert_eq!(pieces.in_slab(&slab), full);
                assert_eq!(pieces.surface_checks.swap(0, Ordering::Relaxed), 1);
                assert!(
                    pieces.is_dynamic(remote),
                    "unselected recipients stay in the snapshot"
                );
                pieces.select_source(Entity::PLACEHOLDER, &[remote, local, local]);
                assert_eq!(
                    pieces.in_slab(&slab),
                    full,
                    "gather order and membership are unchanged"
                );
                assert_eq!(pieces.surface_checks.swap(0, Ordering::Relaxed), 2);
                pieces.select_source(local, &[local]);
                assert!(
                    pieces.in_slab(&slab).is_empty(),
                    "a hull cannot support its own belt"
                );
                assert_eq!(pieces.surface_checks.load(Ordering::Relaxed), 0);
                println!("MEASURED candidate checks per fixture slab: global=2 local=1 empty=0");
            })
            .unwrap();
    }

    /// OPEN GROUND WITH NO OVERLAPPING PIECES PRESERVES EVERY FORCE BIT. The field's original
    /// arithmetic is the driving contract; gathering a remote piece must not change it.
    #[test]
    fn flat_ground_with_no_pieces_gives_bit_identical_track_forces() {
        let reference = bits(&flat_pass(&RubbleBodies::default()));
        assert!(reference.len() > 1);
        for (at, size) in [
            (Vec3::new(50.0, 0.2, 0.0), Vec3::new(2.0, 0.4, 2.0)),
            (Vec3::new(0.0, -0.051, 0.0), Vec3::new(0.2, 0.1, 4.0)),
        ] {
            let mut app = physics();
            let piece = piece_box(&mut app, at, size);
            app.update();
            let actual = app
                .world_mut()
                .run_system_once(move |rubble: RubbleQuery, bodies: Query<PieceData>| {
                    let pieces = RubbleBodies::gather(&rubble, &[piece], &bodies);
                    bits(&flat_pass(&pieces))
                })
                .unwrap();
            assert_eq!(actual, reference);
        }
    }
}
