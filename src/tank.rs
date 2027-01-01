//! Tank simulation and presentation facade.
//!
//! Simulation construction is synchronous and data-driven; the glb remains a presentation-only
//! tree. The public surface deliberately exposes completed-root construction and the one
//! replicated-root exception, never the skeleton assembler itself.

use crate::state::{AppState, GameplaySet, SimPhase};
use bevy::prelude::*;

mod air;
#[cfg(all(test, feature = "audio"))]
pub(crate) use air::tests::{drawn, seat_and_side};
// The battle scene (`OVERMATCH_BATTLE`): its spawn is the scenario's, its runtime `run_offline`'s.
pub(crate) mod battle;
pub(crate) mod belt;
mod deck_stop;
mod gunner;
mod integrity;
pub(crate) mod loading;
mod model;
// `pub(crate)` for its spawn POINTS: `terrain_grid`'s spawn regression test asserts every
// shipped spawn point in one place (see `every_shipped_spawn_point_lands_above_the_shipped_terrain`).
pub(crate) mod scenario;
mod servo;
mod shadow_proxy;
pub(crate) mod shell_load;
mod spawn;
pub(crate) mod stowed;
mod template;
mod view;

pub(crate) use deck_stop::{Barrel, DeckStop, Overtopped};
pub use gunner::GunnerView;
pub(crate) use integrity::authored_attachment;
pub use loading::{WeaponGate, WeaponGateState};
#[cfg(test)]
pub use model::WeaponState;
pub(crate) use model::rig_world_pose;
#[allow(
    unused_imports,
    reason = "the model's facade list; each target and feature set reaches a different subset"
)]
pub use model::{
    CommanderView, Controlled, FuzePicks, Hull, Muzzle, Rig, Roadwheel, Tank, TankRoot, TankServos,
    TankSim, TankViews, TrackSide, Turret, TurretBody, ViewKind, Weapon, WeaponFuzes, WeaponIndex,
    WeaponRound, WeaponSlots,
};
pub(crate) use model::{HullBody, controlled_one, explicit_mass};
pub use scenario::{client_plugin, sp_spawn_plugin};
#[cfg(any(test, feature = "audio"))]
pub(crate) use servo::Motor;
pub(crate) use servo::{
    OverDeck, ServoRest, StreamedServoPose, registered_angle, selected, servo_aim_frame,
};
pub use servo::{
    ServoCommand, ServoIndex, ServoRole, ServoSpec, ServoState, servo_pose, shortest_angle,
};
#[cfg(test)]
pub(crate) use servo::{drive_servos, restore_servo_truth};
pub(crate) use spawn::{attach_replicated_tank_body, spawn_authority};
#[cfg(any(feature = "dev_ui", test))]
pub(crate) use template::proxy_friction;
pub(crate) use template::{Body, CollisionSolid};
#[cfg(feature = "dev_ui")]
pub use view::ViewOf;
pub(crate) use view::{Proxy, proxy_of};
pub use view::{SimParts, TankViewReady, ViewNode, view_attach_plugin};

/// Shared simulation composition and schedule. This stays at the facade so module ownership
/// cannot accidentally move an ordering edge: restoration before gameplay, servo stepping after.
pub fn sim_plugin(app: &mut App) {
    app.add_observer(integrity::shield_authored_collider_transform);
    app.add_observer(integrity::shield_late_authored_marker);
    app.add_observer(integrity::sweep_launched_turret_on_root_despawn);
    app.add_observer(integrity::stop_detached_assembly_servos);
    app.add_systems(
        FixedUpdate,
        servo::restore_servo_truth
            .run_if(in_state(AppState::Playing))
            .before(GameplaySet),
    )
    .add_systems(
        FixedUpdate,
        servo::drive_servos
            .in_set(crate::cost::phases::FixedWork::Servos)
            .run_if(in_state(AppState::Playing))
            .after(GameplaySet),
    )
    .add_systems(
        Update,
        servo::interpolate_servos
            .in_set(ServoView)
            .run_if(in_state(AppState::Playing)),
    )
    // The authority alone marches rounds; a replica's armour sets hold no shell.
    .add_systems(
        FixedPostUpdate,
        stowed::lay
            .in_set(GameplaySet)
            .after(SimPhase::ColliderPoses)
            .before(SimPhase::ProjectileMarch)
            .run_if(not(resource_exists::<crate::ClientReplica>)),
    )
    .add_plugins(view_attach_plugin);
}

/// Ordering owner for the servo view write: a frame's servo states are set before it draws them.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ServoView;
