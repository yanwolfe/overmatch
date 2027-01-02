//! Rays against some of a tank's bodies ([`super::bodies`]), over the very shapes the game's shots are cast
//! against ([`MeshGeometry::trimesh_collider`](crate::bake::MeshGeometry::trimesh_collider)): a ray is carried into
//! each body's own frame, so posing a tank builds no shape. Lengths are metres in the record's frame.

use avian3d::parry::query::{Ray, RayCast};
use avian3d::parry::shape::TriMesh;
use avian3d::prelude::Collider;
use bevy::math::Affine3A;
use bevy::prelude::*;

use super::bodies::Body;

/// A face a ray meets.
#[derive(Clone, Copy)]
pub(super) struct Hit<'a> {
    /// How far along the ray.
    pub(super) at: f32,
    /// The face's own normal, out of its body.
    pub(super) normal: Vec3,
    /// Whether the ray goes into the body there.
    pub(super) enters: bool,
    pub(super) body: &'a Body<'a>,
}

/// A body as rays meet it.
struct Target<'a> {
    body: &'a Body<'a>,
    shape: Collider,
    to_mesh: Affine3A,
    /// Its bounds in the record's frame.
    bounds: (Vec3, Vec3),
}

impl Target<'_> {
    fn mesh(&self) -> &TriMesh {
        (self.shape.shape().as_trimesh()).expect("`trimesh_collider` makes a mesh of triangles")
    }
}

/// Whether a ray comes within the box from `low` to `high` before `reach`.
pub(super) fn is_near((low, high): (Vec3, Vec3), from: Vec3, along: Vec3, reach: f32) -> bool {
    let (mut enters, mut leaves) = (0.0_f32, reach);
    for axis in 0..3 {
        let (from, along) = (from[axis], along[axis]);
        if along == 0.0 {
            if !(low[axis]..=high[axis]).contains(&from) {
                return false;
            }
            continue;
        }
        let (one, other) = ((low[axis] - from) / along, (high[axis] - from) / along);
        enters = enters.max(one.min(other));
        leaves = leaves.min(one.max(other));
    }
    enters <= leaves
}

pub(super) struct Rays<'a>(Vec<Target<'a>>);

impl<'a> Rays<'a> {
    pub(super) fn new(bodies: impl IntoIterator<Item = &'a Body<'a>>) -> Self {
        let target = |body: &'a Body<'a>| Target {
            body,
            shape: body.mesh.trimesh_collider(),
            to_mesh: body.stands.inverse(),
            bounds: bounds(body.corners()),
        };
        Self(bodies.into_iter().map(target).collect())
    }

    /// Every face that the ray from `from` along the unit `along` meets within `reach`, nearest first.
    pub(super) fn all(&self, from: Vec3, along: Vec3, reach: f32) -> Vec<Hit<'a>> {
        let mut met = Vec::new();
        for target in (self.0.iter()).filter(|target| is_near(target.bounds, from, along, reach)) {
            let mesh = target.mesh();
            let ray = Ray::new(
                target.to_mesh.transform_point3(from),
                target.to_mesh.transform_vector3(along),
            );
            for number in (mesh.bvh()).leaves(|node| node.cast_ray(&ray, reach) < f32::MAX) {
                let triangle = mesh.triangle(number);
                let Some(at) = triangle.cast_local_ray(&ray, reach, false) else {
                    continue; // Its box is met and it is not.
                };
                let normal = triangle.scaled_normal();
                met.push(Hit {
                    at,
                    // A normal is carried by the inverse's transpose.
                    normal: (target.to_mesh.matrix3.transpose() * normal).normalize(),
                    enters: normal.dot(ray.dir) < 0.0,
                    body: target.body,
                });
            }
        }
        met.sort_by(|a, b| a.at.total_cmp(&b.at));
        met
    }

    /// The nearest face met within `reach`.
    pub(super) fn first(&self, from: Vec3, along: Vec3, reach: f32) -> Option<Hit<'a>> {
        self.all(from, along, reach).into_iter().next()
    }

    /// The nearest body the ray goes into within `reach`: one it starts in is not it.
    pub(super) fn entered(&self, from: Vec3, along: Vec3, reach: f32) -> Option<Hit<'a>> {
        (self.all(from, along, reach).into_iter()).find(|hit| hit.enters)
    }
}

/// The low and high corners about `points`, one at least.
pub(super) fn bounds(points: impl Iterator<Item = Vec3>) -> (Vec3, Vec3) {
    points
        .map(|at| (at, at))
        .reduce(|(low, high), (at, _)| (low.min(at), high.max(at)))
        .expect("the bake refuses a body without corners")
}
