# `contact_manifolds` as a query and a conversion

Local proposal, unsent. Based on avian3d 0.8.0. Subject: the game's server physics, game state
only.

Classification: **API gap**, upstream-adoptable with no behaviour change.

## The gap

`contact_query::contact_manifolds` (`src/collision/collider/parry/contact_query.rs:158-259`) asks
parry for a pair's manifolds and converts them in one call. The conversion keeps each manifold's
normal and points and drops what parry knew about where they came from: the sub-shape ids
(`subshape1`, `subshape2`) that name the triangle of a heightfield or trimesh, or the part of a
compound, each manifold belongs to. A caller that composes its own contacts with parry's (a contact
source, a per-triangle rule, a diagnostic) must either repeat the parry call and Avian's conversion
privately (`make_pose` is `pub(crate)`) or lose that identity.

## The change

Two public functions, the body of `contact_manifolds` split at its seam, which then calls them:

```rust
/// Parry's contact manifolds between two colliders, each in the first collider's local space.
pub fn parry_contact_manifolds(
    collider1: &Collider, position1: Vector, rotation1: impl Into<Rotation>,
    collider2: &Collider, position2: Vector, rotation2: impl Into<Rotation>,
    prediction_distance: Scalar,
    manifolds: &mut Vec<parry::query::ContactManifold<(), ()>>,
) -> Result<(), UnsupportedShape>;

/// Appends parry's non-empty manifolds as `contact_manifolds` converts them.
pub fn convert_contact_manifolds(
    parry_manifolds: &[parry::query::ContactManifold<(), ()>],
    position1: Vector, rotation1: impl Into<Rotation>, position2: Vector,
    manifolds: &mut Vec<ContactManifold>,
);
```

`contact_manifolds` keeps its signature, its support-map fallback for unsupported shapes and its
output bit for bit: the same parry call with the same pose, the same conversion in the same order.

## Fork lines

61 (MEASURED, `diff --minimal -ruN` of `src/collision/collider/parry/contact_query.rs` against the
published crate). Guard: `src/tests/solid_ground.rs`,
`a_body_on_or_over_the_ground_gets_avians_own_answer`, compares the game's composition of the two
functions with `contact_manifolds` bit for bit.
