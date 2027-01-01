//! The gates and upstream tripwires no single module owns: source scans over the whole tree, gates
//! over every tank asset, the dependency graph's glam pin, and pins on engine behaviour the game
//! relies on. Each file's module doc says what it guards and what its failure means. The netcode
//! layer's own are `net::tests`.
//!
//! A source scan walks `src/` when it runs, this directory included, so a scanner whose own tables
//! or fixtures spell what it hunts for names its own path and skips it.

/// The counting global allocator a zero-allocation test reads.
pub(crate) mod alloc_count;
mod avian_body_query_gap;
mod avian_body_size_metrics;
mod avian_bounds_at_pose;
mod avian_broad_phase_layers;
mod avian_child_pose_churn;
mod avian_collider_of_removal;
mod avian_contact_pruning;
mod avian_contact_reduction;
mod avian_island_sleep;
mod avian_moved_aabb_prune;
mod avian_moved_lists;
mod avian_narrow_phase;
mod avian_prepared_mass;
mod avian_reaction_bound;
mod avian_spawn_batch;
mod avian_step_instants;
mod avian_swept_ccd;
mod avian_warm_start;
mod bevy_ktx2_uastc_fallback;
mod bevy_mesh_removal_lifecycle;
mod bevy_shadow_view_render_layers;
mod default_plugins_root;
mod determinism_deps;
mod doc_citations;
mod drawn_maps;
mod flow_boundary;
/// The GPU a test computes or draws on, one test at a time.
pub(crate) mod gpu;
mod gpu_layout;
mod parry_manifold_witness;
mod solid_ground;
mod steering_boundary;
mod ui_ascii;

/// Fixture (rad): how far the round of [`tank_views`] falls below its bore, at every range.
pub(crate) const FALL: f32 = 0.02;

/// Open view gates for controlled-rig fixtures; commander framing stays owned by camera data. The
/// sight looks out of the bore through a glass of `gunner_fov` radians.
pub(crate) fn tank_views(gunner_fov: f32) -> crate::tank::TankViews {
    use bevy::math::{Vec2, Vec3};
    crate::tank::TankViews {
        gunner: crate::tank::GunnerView::test(
            crate::firecontrol::lay::SightLine::new(
                Vec3::ZERO,
                Vec3::ZERO,
                Vec2::ZERO,
                1000.0,
                0.0,
            ),
            crate::sight::instrument::Instrument::test(gunner_fov.to_degrees(), 0.0, 4000.0),
            crate::firecontrol::RangeTable::test_fixed(FALL),
        ),
        commander: crate::tank::CommanderView {
            fov: crate::camera::COMMANDER_FOV_BEFORE_BIND,
            pivot: Vec3::Y,
            eyes: Vec3::Y,
            requires: Vec::new(),
        },
    }
}

/// Stand a box of `size` about `centre` on the terrain layer, where a spatial query meets it without a
/// physics step.
pub(crate) fn stand_box(
    world: &mut bevy::prelude::World,
    centre: bevy::math::Vec3,
    size: bevy::math::Vec3,
) -> bevy::prelude::Entity {
    use avian3d::collider_tree::{ColliderTreeProxy, ColliderTrees};
    use avian3d::prelude::{
        Collider, ColliderAabb, CollisionLayers, LayerMask, Position, Rotation,
    };
    let layers = CollisionLayers::new([crate::Layer::Terrain], LayerMask::ALL);
    let shape = Collider::cuboid(size.x, size.y, size.z);
    let collider = (world.spawn((Position(centre), Rotation::default(), shape, layers))).id();
    (world.resource_mut::<ColliderTrees>())
        .standalone_tree
        .add_proxy(
            ColliderAabb::new(centre, size / 2.0).into(),
            ColliderTreeProxy {
                collider,
                body: None,
                layers,
                flags: Default::default(),
            },
        );
    collider
}

/// Give `tank`, a bare root, what a spawn builds for a gunner or a script to lay its gun by. Fixture:
/// open views, and one node on the root's own pose for its hull, both of the gunner's servos and its
/// muzzle.
pub(crate) fn rig_on(world: &mut bevy::prelude::World, tank: bevy::prelude::Entity) {
    use crate::tank::{Hull, Rig, ServoIndex, ServoRest, ServoRole, ServoSpec, TankServos};
    use bevy::prelude::{ChildOf, GlobalTransform, Quat, Transform};
    let node = world
        .spawn((
            Hull,
            ServoSpec::test_continuous(ServoRole::Yaw, 1.0),
            ServoRest(Quat::IDENTITY),
            ServoIndex(0),
            Transform::IDENTITY,
            GlobalTransform::IDENTITY,
            ChildOf(tank),
        ))
        .id();
    world.entity_mut(tank).insert((
        Rig {
            hull: node,
            turret: node,
            gunner_yaw: node,
            gun: node,
            muzzle: node,
        },
        TankServos::for_count(1),
        tank_views(0.8),
    ));
}

/// Fixture: a reproducible stream (xorshift64*), so a failing test names the same sample every
/// run.
pub(crate) struct Xorshift(pub(crate) u64);

impl Xorshift {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// In `[0, 1)`, at f64's 53 bits.
    pub(crate) fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// In `[-1, 1)`, at f32's 24 bits.
    pub(crate) fn signed(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 23) as f32 - 1.0
    }

    /// In `0..n`.
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// `OVERMATCH_BLESS=1`, the one switch of every pinned-output test: set, a test that pins an output
/// to a file writes today's output to that file, and the diff is the review. Its
/// users: `ballistics::pen_cam::bless_scenarios` and the spall cone's direction bits
/// (`ballistics::spall_cone`).
pub(crate) fn bless() -> bool {
    crate::env_flag("OVERMATCH_BLESS", false).unwrap_or_else(crate::refuse_start)
}

/// A click with the first button on `entity`, at no place: no window or renderer is needed to deliver it.
pub(crate) fn primary_click(entity: bevy::prelude::Entity) -> bevy::picking::events::PointerClick {
    use bevy::camera::NormalizedRenderTarget;
    use bevy::picking::backend::HitData;
    use bevy::picking::pointer::{Location, PointerId};
    use bevy::prelude::*;
    PointerClick {
        entity,
        pointer: Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1,
                    height: 1,
                },
                position: Vec2::ZERO,
            },
        ),
        button: PointerButton::Primary,
        hit: HitData::new(Entity::PLACEHOLDER, 0.0, None, None),
        duration: std::time::Duration::ZERO,
        count: 1,
    }
}
