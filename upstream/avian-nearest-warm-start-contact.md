# A pair's stored contact impulses are dropped or handed out twice between steps

Found in a game using avian3d. Local draft; not filed.

**Crate:** avian3d 0.8.0 (crates.io). **Status:** not sent. `main` at 2c2d6934 (2026-11-04)
differs from 0.8.0 in `src/` only in `dynamics/ccd/mod.rs` (MEASURED), so the defects and the diff
hold there too (DERIVED).

## Defect

Warm starting gives each contact the impulse it ended the last step with. Between the narrow phase
(`src/collision/narrow_phase/system_param.rs:892-910`) and `ContactManifold::match_contacts`
(`src/collision/contact_types/mod.rs:435-476`) a pair at rest can start a step with less, or more,
than it stored:

1. A pair of more than four manifolds is not matched at all, so all its points start from nothing.
   A `TODO` there calls the limit arbitrary, "mainly to skip dense trimeshes". A trimesh or
   heightfield gives one manifold per triangle, and a grid node touches six triangles, so any body
   standing over a node loses its whole load every step.
2. The impulse of a point that is gone is dropped, though the contact still bears it beside the
   place. Parry adds the deepest point, without feature IDs, on top of a clipped corner; when another
   corner becomes the deepest, the share stored at the first is lost. The second `TODO` there asks
   for these leftovers.
3. New points choose their predecessors, so two new points can copy one stored impulse, and a later
   manifold overwrites the match of an earlier one. Triangles number their features alike, so points
   of neighbouring triangles copy each other's impulses at any distance.
4. Two `PackedFeatureId::UNKNOWN` IDs compare equal, so a point without IDs copies the first other
   one, at any distance, and the search by position never runs for it.
5. The position test parses as `(unknown && direct) || swapped`, so its second half also matches
   points whose known IDs differ.

The game met 1 and 2 under a parked tank that never comes to rest on rubble. MEASURED: the force
between the hull and a light piece under it jumps in the steps where the piece's ground contact starts
with less than it stored (correlation 0.75 to 0.91), and one 135 kg piece's ground pair was over the
limit in 28 of 63 steps.

## Minimal repro

In the module's scope. 0.8.0, called per manifold as its narrow phase does, gives 2.0: the second
manifold overwrites the first (defects 3 and 5; DERIVED, not compiled here).

```rust
#[test]
fn a_departed_points_impulse_joins_the_point_beside_it() {
    let point = |id: Option<u32>, impulse| {
        let mut point = ContactPoint::new(Vector::ZERO, Vector::ZERO, RVector::ZERO, 0.0);
        if let Some(id) = id {
            point = point.with_feature_ids(PackedFeatureId::face(id), PackedFeatureId::vertex(id));
        }
        point.warm_start_normal_impulse = impulse;
        point
    };
    // A corner and its twin without IDs, each bearing a share; the twin is gone in the next step.
    let previous = [
        ContactManifold::new([point(Some(1), 1.0)], Vector::Y),
        ContactManifold::new([point(None, 2.0)], Vector::Y),
    ];
    let mut manifolds = [ContactManifold::new([point(Some(1), 0.0)], Vector::Y)];
    ContactManifold::match_contacts(&mut manifolds, &previous, 0.1);

    assert_eq!(manifolds[0].points[0].warm_start_normal_impulse, 3.0);
}
```

## Fix

Match the whole pair at once, and let each previous point choose its receiver. Against the pristine
crate (`a/` and `b/` are the crate root):

```diff
--- a/src/collision/contact_types/mod.rs
+++ b/src/collision/contact_types/mod.rs
@@ -336,6 +336,10 @@
     }
 }
 
+/// How far apart two normals may be (20 degrees) for one to carry on a load pressed along the
+/// other. Beyond it more than a third of the load would push sideways.
+const SAME_NORMAL_COS: f32 = 0.9397;
+
 /// A contact manifold describing a contact surface between two colliders,
 /// represented by a set of [contact points](ContactPoint) and surface properties.
 ///
@@ -426,51 +430,81 @@
             .unwrap_or(0.0)
     }
 
-    /// Copies impulses from previous contacts to matching contacts in `self`.
+    /// Hands the impulses a pair's `previous` manifolds stored at the end of the last step to its
+    /// new `manifolds`, whose points arrive with none: what a contact carries at the end of a step,
+    /// it carries into the next.
     ///
-    /// Contacts are first matched based on their [feature IDs](PackedFeatureId), and if they are unknown,
-    /// matching is done based on contact positions using the given `distance_threshold`
-    /// for determining if points are too far away from each other to be considered matching.
-    #[inline]
-    pub fn match_contacts(&mut self, previous_contacts: &[ContactPoint], distance_threshold: f32) {
-        // The squared maximum distance for two contact points to be considered matching.
-        let distance_threshold_squared = distance_threshold.powi(2);
+    /// Each previous point hands on its normal impulse and its friction once, to the nearest new
+    /// point that can carry them, which adds up what it is handed. So a load whose own point has
+    /// gone joins the point beside it, within Coulomb's bound. With no such point the load has left
+    /// the contact.
+    ///
+    /// A new point can carry a load if its normal is within `SAME_NORMAL_COS` of the one it pressed
+    /// along, and it is either
+    /// - the same contact: equal, known [feature IDs](PackedFeatureId) and one anchor or both within
+    ///   `distance_threshold`. A corner keeps its place on its own body however fast it slides.
+    ///   Triangles number their features alike, so with both anchors moved it is another's; or
+    /// - in the same place: both anchors within `distance_threshold`.
+    ///
+    /// The same contact goes first, then the nearer one. A turn of the normal counts as its chord at
+    /// `distance_threshold`, so planes that meet at a corner each keep their own load. Ties go to
+    /// the lesser IDs, then the lesser anchor: order decides nothing but the rounding of a sum.
+    ///
+    /// A pair's collider order is fixed when it is created, so first compares with first. The cost
+    /// is the pressed previous points times the new ones.
+    pub fn match_contacts(manifolds: &mut [Self], previous: &[Self], distance_threshold: f32) {
+        let threshold_squared = distance_threshold.powi(2);
 
-        for contact in self.points.iter_mut() {
-            for previous_contact in previous_contacts.iter() {
-                // If the feature IDs match, copy the contact impulses over for warm starting.
-                if (contact.feature_id1 == previous_contact.feature_id1
-                    && contact.feature_id2 == previous_contact.feature_id2) ||
-                    // we have to check both directions because the entities are sorted in order
-                    // of aabb.min.x, which could have changed even the two objects in contact are the same
-                    (contact.feature_id2 == previous_contact.feature_id1
-                    && contact.feature_id1 == previous_contact.feature_id2)
-                {
-                    contact.warm_start_normal_impulse = previous_contact.warm_start_normal_impulse;
-                    contact.warm_start_tangent_impulse =
-                        previous_contact.warm_start_tangent_impulse;
-                    break;
+        for previous_manifold in previous {
+            for previous_point in &previous_manifold.points {
+                // No load to hand on: friction without pressure is outside Coulomb's bound.
+                if previous_point.warm_start_normal_impulse == 0.0 {
+                    continue;
                 }
+                let known = previous_point.feature_id1 != PackedFeatureId::UNKNOWN
+                    && previous_point.feature_id2 != PackedFeatureId::UNKNOWN;
 
-                let unknown_features = contact.feature_id1 == PackedFeatureId::UNKNOWN
-                    || contact.feature_id2 == PackedFeatureId::UNKNOWN;
+                // The least rank so far, with its manifold and point.
+                let mut nearest: Option<((bool, f32, u32, u32, _), usize, usize)> = None;
+                for (m, manifold) in manifolds.iter().enumerate() {
+                    let cos = manifold.normal.dot(previous_manifold.normal);
+                    if cos < SAME_NORMAL_COS {
+                        continue;
+                    }
+                    // The squared chord between two unit vectors is 2 (1 - cos).
+                    let turned = 2.0 * (1.0 - cos) * threshold_squared;
 
-                // If the feature IDs are unknown and the contact positions match closely enough,
-                // copy the contact impulses over for warm starting.
-                if unknown_features
-                    && (contact.anchor1.distance_squared(previous_contact.anchor1)
-                        < distance_threshold_squared
-                        && contact.anchor2.distance_squared(previous_contact.anchor2)
-                            < distance_threshold_squared)
-                    || (contact.anchor1.distance_squared(previous_contact.anchor2)
-                        < distance_threshold_squared
-                        && contact.anchor2.distance_squared(previous_contact.anchor1)
-                            < distance_threshold_squared)
-                {
-                    contact.warm_start_normal_impulse = previous_contact.warm_start_normal_impulse;
-                    contact.warm_start_tangent_impulse =
-                        previous_contact.warm_start_tangent_impulse;
-                    break;
+                    for (p, point) in manifold.points.iter().enumerate() {
+                        let moved1 = point.anchor1.distance_squared(previous_point.anchor1);
+                        let moved2 = point.anchor2.distance_squared(previous_point.anchor2);
+                        let same_contact = known
+                            && point.feature_id1 == previous_point.feature_id1
+                            && point.feature_id2 == previous_point.feature_id2;
+                        let moved = if same_contact {
+                            moved1.min(moved2)
+                        } else {
+                            moved1.max(moved2)
+                        };
+                        if moved >= threshold_squared {
+                            continue;
+                        }
+                        let rank = (
+                            !same_contact,
+                            moved1 + moved2 + turned,
+                            point.feature_id1.0,
+                            point.feature_id2.0,
+                            point.anchor1.to_array(),
+                        );
+                        if nearest.is_none_or(|(least, _, _)| rank < least) {
+                            nearest = Some((rank, m, p));
+                        }
+                    }
+                }
+
+                if let Some((_, m, p)) = nearest {
+                    let point = &mut manifolds[m].points[p];
+                    point.warm_start_normal_impulse += previous_point.warm_start_normal_impulse;
+                    point.warm_start_tangent_impulse += previous_point.warm_start_tangent_impulse;
                 }
             }
         }
--- a/src/collision/narrow_phase/system_param.rs
+++ b/src/collision/narrow_phase/system_param.rs
@@ -889,25 +889,21 @@
 
                 // TODO: Manifold reduction
 
-                // TODO: This condition is pretty arbitrary, mainly to skip dense trimeshes.
-                //       If we let Parry handle contact matching, this wouldn't be needed.
-                if contacts.manifolds.len() <= 4 && self.config.match_contacts {
+                if self.config.match_contacts {
                     // TODO: Cache this?
                     let distance_threshold = 0.1 * self.length_unit.0;
 
-                    for manifold in contacts.manifolds.iter_mut() {
-                        for previous_manifold in old_manifolds.iter() {
-                            manifold.match_contacts(&previous_manifold.points, distance_threshold);
-                        }
-                    }
+                    ContactManifold::match_contacts(
+                        &mut contacts.manifolds,
+                        &old_manifolds,
+                        distance_threshold,
+                    );
                 }
 
                 // Record how many manifolds were added or removed.
                 // This is used to add or remove contact constraints in the `ConstraintGraph` for persistent contacts.
                 contacts.manifold_count_change =
                     contacts.manifolds.len() as i32 - old_manifolds.len() as i32;
-
-                // TODO: For unmatched contacts, apply any leftover impulses from the previous frame.
 
                 if touching && !was_touching {
                     // The colliders started touching.
```

## Notes

- `match_contacts` changes its signature: it takes the pair's manifolds, since neither "once" nor
  "nearest" can be decided one manifold at a time.
- The swapped comparisons go: a pair keeps the collider order it was created with.
- Equal IDs need one anchor in reach, where 0.8.0 asks for none: with the previous point choosing,
  equal IDs of two triangles would otherwise move a load between them.
- The limit of four manifolds guarded a cost. The search skips previous points that bear nothing, so
  a dense mesh costs its loaded points times its new ones. The largest loaded pair the game recorded
  had 44 points (MEASURED): at most 1,936 comparisons a step (DERIVED); its time is not measured.
- The 20 degrees between normals is a choice. Some bound is needed, or a load crosses to an opposing
  face in the same place.

## Local verification

`src/tests/avian_warm_start.rs`:
`each_stored_impulse_is_handed_on_once_to_the_contact_that_still_stands_there` (the law, in every
order of manifolds) and `a_body_over_many_triangles_keeps_its_load_between_steps` (the narrow phase,
six manifolds).
