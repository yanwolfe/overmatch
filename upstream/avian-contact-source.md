# A collision hook that generates a pair's contacts

Local proposal, unsent. Based on avian3d 0.8.0. Subject: the game's server physics (loose pieces
and hulls on the terrain), game state only.

Classification: **game divergence, through a narrow fork hook**. The law it serves has one
game-side owner, `src/avian_ext/solid_ground.rs`; this draft proposes the extension point, not the
law.

## The need

The game's terrain is one parry `HeightField`. Parry answers it one triangle at a time and from the
triangle's front only, so a body pressed or born under the surface loses its terrain contact once
its shortest way out of a triangle is through the triangle's back, and falls through. The game's
law keeps parry's manifolds and adds, for each triangle parry left without a point that the body is
buried under, the solid's contact along the triangle's normal. It needs to compute a pair's
manifolds itself, with parry's raw manifolds (their sub-shape ids name the triangles parry answered)
in hand.

The 0.8.0 extension points cannot do it:
- `CollisionHooks::modify_contacts` (`src/collision/hooks.rs:187`) runs only for a pair whose
  manifolds are non-empty after pruning (`src/collision/narrow_phase/system_param.rs:876-881`):
  a body wholly under the surface has none, so the hook never sees it.
- It receives Avian's converted manifolds, which have dropped parry's sub-shape ids
  (`src/collision/collider/parry/contact_query.rs:229-258`), and they are already pruned to four
  points (`system_param.rs:868-870`).
- A custom `AnyCollider` replaces the collider type for every body in the app.

## The extension

A resource holding a function the narrow phase calls before `AnyCollider::contact_manifolds_with_context`
for every pair within reach; it fills the pair's manifolds and returns `true`, or returns `false`
and leaves the pair to Avian. The default declines every pair, so behaviour is unchanged until an
application installs one. Avian then prunes, matches, hooks and solves the manifolds as its own.

```rust
#[derive(Resource)]
pub struct ContactSource<C: AnyCollider>(
    pub fn(&C, Vector, Rotation, &C, Vector, Rotation, f32, &mut Vec<ContactManifold>) -> bool,
);
```

A function pointer, as the fork's `ContactMatcher`, keeps the parallel pair loop free of system
parameters. Upstream would more likely want it as a `CollisionHooks` method,
`generate_contacts(&self, collider1, collider2, …) -> Option<…>`, gated by an
`ActiveCollisionHooks` flag, so an application's hooks can read the ECS. Either form needs the raw
query and the conversion as separate public functions:
[avian-contact-manifold-split.md](avian-contact-manifold-split.md).

## Fork lines

31 (MEASURED, `diff --minimal -ruN` against the published crate): 17 in
`src/collision/narrow_phase/mod.rs` (the resource and its registration), 14 in
`src/collision/narrow_phase/system_param.rs` (its field and the call). Guards:
`src/tests/solid_ground.rs` and `track::stop_contacts::tests::a_buried_stop_face_bears_its_supplements_with_the_grounds_grip`.
