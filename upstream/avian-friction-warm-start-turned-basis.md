# The 3D friction warm start is re-applied along turned tangent directions

Found in a game using avian3d. Local draft; not filed.

**Crate:** avian3d 0.8.0 (crates.io). **Status:** not sent. The diff below is generated from the
pristine crate (`diff -ruN`) and applies to it (`patch --dry-run`); the library compile check was
not run on it. The game's fork carries the same change in the same form, which compiles, passes
the witness below and was measured. Upstream `main`, read 2026-12-02 on GitHub:
`compute_tangent_directions`, the `Vec2` field and `store_contact_impulses` are unchanged.

## Defect

In 3D, `ContactConstraint::generate` (`src/dynamics/solver/contact/mod.rs:152`) takes its two
tangent directions from `compute_tangent_directions` (`:419`): the first is the direction of the
bodies' relative linear velocity in the contact plane, the second its cross product with the
normal. `store_contact_impulses` (`src/dynamics/solver/plugin.rs:1058`) stores the friction
impulse as its two components along those directions, in `ContactPoint::warm_start_tangent_impulse:
Vec2` (`src/collision/contact_types/mod.rs:665`). The next step computes new directions from the
new relative velocity and warm-starts with the old components along them
(`ContactTangentPart::generate`, then `ContactConstraint::warm_start`).

The components mean nothing once the directions turn. For a body at rest under friction the
relative velocity is solver noise, so its direction, and the first tangent with it, can turn by
any angle from one step to the next: the warm start applies a friction impulse of the right size
in a wrong direction, the solver spends its iterations undoing it, and the leftover velocity sets
the next step's direction. A resting body keeps creeping instead of coming to rest.
`ContactTangentPart` clamps the 3D impulse to a circle (`clamp_length_max`), so the choice of
direction within the plane has no effect on the friction law itself; only the warm start depends on
it.

## Fix

Store the friction impulse in world space and re-express it along each step's own directions.
Where the directions do not turn this is the old warm start, to rounding. The alternative, a
tangent basis taken from the normal alone, keeps the warm start valid while the normal holds still,
but that basis still goes stale when the normal moves; a world-space impulse projects onto the new
plane either way. 2D keeps its scalar, because the 2D tangent is the normal's perpendicular and no
basis turns.

Against the pristine crate (`a/` and `b/` are the crate root):

```diff
--- a/src/collision/contact_types/mod.rs
+++ b/src/collision/contact_types/mod.rs
@@ -656,13 +656,16 @@
     #[cfg(feature = "2d")]
     #[doc(alias = "warm_start_friction_impulse")]
     pub warm_start_tangent_impulse: f32,
-    /// The frictional impulse used to warm start the contact solver.
+    /// The frictional impulse used to warm start the contact solver, in world space: the impulse
+    /// the second body receives, the first receiving its negative.
     ///
     /// This corresponds to the clamped accumulated impulse from the last substep
-    /// of the previous time step.
+    /// of the previous time step. It is stored as a world-space vector rather than as
+    /// components along the step's tangent directions, because those directions follow the
+    /// bodies' relative velocity and turn from one step to the next.
     #[cfg(feature = "3d")]
     #[doc(alias = "warm_start_friction_impulse")]
-    pub warm_start_tangent_impulse: Vec2,
+    pub warm_start_tangent_impulse: Vector,
     /// The contact feature ID on the first shape. This indicates the ID of
     /// the vertex, edge, or face of the contact, if one can be determined.
     pub feature_id1: PackedFeatureId,
@@ -691,7 +694,7 @@
             #[cfg(feature = "2d")]
             warm_start_tangent_impulse: 0.0,
             #[cfg(feature = "3d")]
-            warm_start_tangent_impulse: Vec2::ZERO,
+            warm_start_tangent_impulse: Vector::ZERO,
             feature_id1: PackedFeatureId::UNKNOWN,
             feature_id2: PackedFeatureId::UNKNOWN,
         }
--- a/src/dynamics/solver/contact/mod.rs
+++ b/src/dynamics/solver/contact/mod.rs
@@ -155,6 +155,17 @@
         let mut points = Vec::with_capacity(manifold.points.len());
 
         for point in manifold.points.iter() {
+            #[cfg(feature = "2d")]
+            let warm_start_tangent_impulse = point.warm_start_tangent_impulse;
+            // The stored world-space friction impulse along this step's tangent directions. The
+            // two dot products invert `store_contact_impulses`' sum only for orthonormal
+            // directions, so for a unit `manifold.normal`.
+            #[cfg(feature = "3d")]
+            let warm_start_tangent_impulse = tangent_part::TangentImpulse::new(
+                point.warm_start_tangent_impulse.dot(tangents[0]),
+                point.warm_start_tangent_impulse.dot(tangents[1]),
+            );
+
             // Use fixed world-space anchors.
             // This improves rolling behavior for shapes like balls and capsules.
             let anchor1 = point.anchor1;
@@ -180,7 +191,7 @@
                     anchor1,
                     anchor2,
                     tangents,
-                    warm_start_enabled.then_some(point.warm_start_tangent_impulse),
+                    warm_start_enabled.then_some(warm_start_tangent_impulse),
                 )),
                 anchor1,
                 anchor2,
--- a/src/dynamics/solver/plugin.rs
+++ b/src/dynamics/solver/plugin.rs
@@ -1074,14 +1074,29 @@
                 );
             };
 
+            #[cfg(feature = "3d")]
+            let tangents = constraint.tangent_directions();
             for (contact, constraint_point) in
                 manifold.points.iter_mut().zip(constraint.points.iter())
             {
                 contact.warm_start_normal_impulse = constraint_point.normal_part.impulse;
-                contact.warm_start_tangent_impulse = constraint_point
-                    .tangent_part
-                    .as_ref()
-                    .map_or(default(), |part| part.impulse);
+                #[cfg(feature = "2d")]
+                {
+                    contact.warm_start_tangent_impulse = constraint_point
+                        .tangent_part
+                        .as_ref()
+                        .map_or(default(), |part| part.impulse);
+                }
+                // The part's components are along this step's tangent directions.
+                #[cfg(feature = "3d")]
+                {
+                    contact.warm_start_tangent_impulse = constraint_point
+                        .tangent_part
+                        .as_ref()
+                        .map_or(default(), |part| {
+                            part.impulse.x * tangents[0] + part.impulse.y * tangents[1]
+                        });
+                }
                 contact.normal_impulse = constraint_point.normal_part.total_impulse;
             }
         }
```

In 3D, every other use of the field stays correct for a world-space vector.
`ContactManifold::match_contacts` copies it between points of one contact pair, whose collider
order is fixed when the pair is created, so the vector keeps its meaning, including a match in
swapped feature order. Its comment ("the entities are sorted in order of aabb.min.x, which could
have changed even the two objects in contact are the same") is stale: the code fixes a pair's
collider order when it creates the pair, and this fix relies on that. A normal that reverses within a pair keeps the tangent plane,
and the projection returns the same impulse; the `Vec2` reversed its second component there.
`ContactPoint::flip` and `flipped` negate it, which is the right remap for swapped bodies; negating
both `Vec2` components was itself wrong for the first direction, which a swap reverses (it keeps
the second). No code in the crate calls `flip`. The field changes type, so this is a breaking change
for code that reads it.

## Witness

One manifold of four points: a dynamic unit box held by static friction on a static slab under
gravity of (2, −9.81, 0) m/s², friction 0.5. Set the box's velocity to 1 mm/s along X+Z for one
step and along X−Z for the next, so the first tangent direction turns a quarter turn and the
impulse holding the box along X has a part along both directions of each step. Read each point's
friction impulse in world space (its tangent part's components along `tangent_directions()`) after
the first step (its constraints stand until the next step prepares its own) and at the start of
the second, after constraint generation. With the fix the second is the first projected onto the
second step's contact plane at every point, to rounding, and the stored field equals the first.
0.8.0 re-applies the first step's components along the second step's directions: the impulse that
held the box along X is applied a quarter turn away. The game runs this witness on its fork through
the whole pipeline (narrow phase, matching, solver), and it passes.

## Measured effect in the game

MEASURED in the game's server, a field of loose building pieces (600–800 convex pieces on a
heightfield and on each other), the same recorded drives with and without this change:

- a felled house with no vehicle near it, five drives: resting pieces' median drift over 1 s,
  5–15 s after the felling, falls from 4.4–7.8 mm/s to 0.30–0.52 mm/s, and the warm starts that miss
  the stored impulse by 1 % of a piece's weight per substep fall from 78–83 % of points to 0.1 %
  or less. When the pile's island goes to sleep still varies widely either way: over six drives,
  7.6–127 s after the felling with the change, 25–116 s without;
- two vehicles driving through rubble for 600 s, three drives: awake pieces in the vehicles'
  islands fall by 42 %, 20 % and 18 %, and on the first the server's tick by about half (relative,
  one machine).

Those readings came from the same arithmetic behind a switch. The diff above, in exactly this
form, reproduces them on the first vehicle drive (336.6 against 194.3 awake pieces per tick in the
vehicles' islands) and on the first felled-house drive (the pile asleep 13.25 s after the felling
against 38.25 s; drift 5–15 s after it 0.35 mm/s against 7.81).
