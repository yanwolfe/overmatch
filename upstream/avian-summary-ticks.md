# Pose and shape components carry no summary tick

**Crate:** avian3d 0.8.0. **Status:** not sent. Local draft; no external action taken.

## Cost

Bevy 0.20 offers `#[component(summary_tick)]`: the last write anywhere in one table's column, by
which contiguous iteration passes over a table nobody wrote. Avian's components do not ask for it,
so no reader outside or inside the crate can use it, and every `Changed<Position>`-like filter asks
every collider in every step, standing ones included.

MEASURED in the game's server with 30 tanks at rest among 20,000 standing static colliders, hosted,
two CPUs: seven such scans took 0.03 to 0.13 ms of CPU a tick each.

## Proposed patch

`#[component(summary_tick)]` on `Position`, `Rotation`, `Collider`, `CollisionLayers`,
`ColliderTransform` and `ColliderOf`. All are stored in tables, which the attribute needs. A write
pays one relaxed atomic store more.

Against the published crate:

```diff
--- a/src/physics_transform/transform.rs
+++ b/src/physics_transform/transform.rs
@@ -39,6 +39,7 @@
 /// }
 /// ```
 #[derive(Reflect, Clone, Copy, Component, Debug, Default, Deref, DerefMut, PartialEq, From)]
+#[component(summary_tick)]
 #[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
 #[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
 #[reflect(Debug, Component, Default, PartialEq)]
@@ -723,6 +724,7 @@
 /// ```
 #[cfg(feature = "3d")]
 #[derive(Reflect, Clone, Copy, Component, Debug, Default, Deref, DerefMut, PartialEq)]
+#[component(summary_tick)]
 #[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
 #[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
 #[reflect(Debug, Component, Default, PartialEq)]
--- a/src/collision/collider/parry/mod.rs
+++ b/src/collision/collider/parry/mod.rs
@@ -370,6 +370,7 @@
 ///
 /// `Collider` is currently not `Reflect`. If you need to reflect it, you can use [`ColliderConstructor`] as a workaround.
 #[derive(Clone, Component, Debug)]
+#[component(summary_tick)]
 #[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
 #[require(
     ColliderMarker,
--- a/src/collision/collider/layers.rs
+++ b/src/collision/collider/layers.rs
@@ -355,7 +355,7 @@
 /// assert!((layers.memberships & 0b0011) != 0);
 /// ```
 #[derive(Reflect, Clone, Copy, Component, Debug, PartialEq, Eq)]
-#[component(immutable)]
+#[component(immutable, summary_tick)]
 #[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
 #[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
 #[reflect(Debug, Component, PartialEq)]
--- a/src/collision/collider/collider_transform/mod.rs
+++ b/src/collision/collider/collider_transform/mod.rs
@@ -14,6 +14,7 @@
 /// without having to traverse deeply nested hierarchies. It's updated automatically,
 /// so you shouldn't modify it manually.
 #[derive(Reflect, Clone, Copy, Component, Debug, PartialEq)]
+#[component(summary_tick)]
 #[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
 #[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
 #[reflect(Debug, Component, PartialEq)]
--- a/src/collision/collider/collider_hierarchy/mod.rs
+++ b/src/collision/collider/collider_hierarchy/mod.rs
@@ -46,6 +46,7 @@
 /// [`Relationship`]: bevy::ecs::relationship::Relationship
 #[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Reflect)]
 #[component(immutable, on_insert = <ColliderOf as Relationship>::on_insert, on_discard = <ColliderOf as Relationship>::on_discard)]
+#[component(summary_tick)]
 #[require(ColliderTransform)]
 #[cfg_attr(feature = "serialize", derive(serde::Serialize, serde::Deserialize))]
 #[cfg_attr(feature = "serialize", reflect(Serialize, Deserialize))]
```
