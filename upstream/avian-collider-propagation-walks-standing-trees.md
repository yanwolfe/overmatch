# Collider propagation walks every standing tree in every step

**Crate:** avian3d 0.8.0. **Status:** not sent. Local draft; no external action taken.

## Defect

`propagate_collider_transforms` walks each tree that holds a collider, in every step. It writes a
`ColliderTransform` only below a node whose `Transform` or `ChildOf` changed or that got its
`ColliderTransform` since the last run, so the walk of a standing tree writes nothing. A world of
static bodies with child colliders pays for all of them in each step.

MEASURED in the game's server with 30 tanks at rest among 20,000 standing static colliders, hosted,
two CPUs: 0.68 ms of CPU a tick, the second dearest system of the tick.

## Proposed patch

Ask for the nodes with one of those three changes first, gather their roots, and walk those alone.
The results are the same: the walks left out are those that wrote nothing. Over
`avian-collider-propagation-floor-counts-roots.md`:

```diff
--- a/src/collision/collider/collider_transform/plugin.rs
+++ b/src/collision/collider/collider_transform/plugin.rs
@@ -4,7 +4,7 @@
     prelude::*,
 };
 use bevy::{
-    ecs::{intern::Interned, schedule::ScheduleLabel},
+    ecs::{entity::EntityHashSet, intern::Interned, schedule::ScheduleLabel},
     prelude::*,
 };
 
@@ -103,26 +103,49 @@
 /// the total transform relative to the body.
 ///
 /// This is largely a clone of `propagate_transforms` in `bevy_transform`.
+///
+/// OVERMATCH PATCH: it walks the trees holding a node with one of the changes it writes for; in any
+/// other it would write nothing.
 #[allow(clippy::type_complexity)]
 pub(crate) fn propagate_collider_transforms(
     mut root_query: Query<
         (Entity, Ref<Transform>, &Children),
         (Without<ChildOf>, With<AncestorMarker<ColliderMarker>>),
     >,
-    collider_query: Query<
-        (
-            Ref<Transform>,
-            Option<&mut ColliderTransform>,
-            Option<&Children>,
-        ),
-        (With<ChildOf>, ShouldPropagate),
-    >,
+    mut colliders: ParamSet<(
+        Query<
+            Entity,
+            (
+                ShouldPropagate,
+                Or<(Changed<Transform>, Changed<ChildOf>, Added<ColliderTransform>)>,
+            ),
+        >,
+        Query<
+            (
+                Ref<Transform>,
+                Option<&mut ColliderTransform>,
+                Option<&Children>,
+            ),
+            (With<ChildOf>, ShouldPropagate),
+        >,
+    )>,
     parent_query: Query<(Entity, Ref<Transform>, Has<RigidBody>, Ref<ChildOf>), ShouldPropagate>,
+    parents: Query<&ChildOf>,
+    mut changed_roots: Local<EntityHashSet>,
 ) {
+    changed_roots.clear();
+    changed_roots.extend(colliders.p0().iter().map(|node| parents.root_ancestor(node)));
+    if changed_roots.is_empty() {
+        return;
+    }
+    let collider_query = colliders.p1();
     // OVERMATCH PATCH: a root owns a whole hierarchy, so the per-entity dispatch floor
     // counts roots instead of the descendants walked and serializes substantial work.
-    root_query.par_iter_mut().for_each(
-        |(entity, transform, children)| {
+    root_query.par_iter_many_unique_mut(&*changed_roots).for_each(
+        |root| {
+            let Ok((entity, transform, children)) = root else {
+                return; // A collider with nothing above or below it.
+            };
             for (child, child_transform, is_child_rb, child_of) in parent_query.iter_many(children).matched() {
                 assert_eq!(
                     child_of.parent(), entity,
```

## Local verification

`a_colliders_offset_follows_each_change_above_it` turns a mount above a collider, hangs the collider
on another mount, and gives a standing node its collider while the body's `GlobalTransform` is out of
date; each needs its own part of the filter.
