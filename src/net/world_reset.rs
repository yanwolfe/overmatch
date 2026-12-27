//! Battle-scoped environment construction, game state only. The replicated Battle number is
//! the transition; ledgers and pose carriers name that generation so arrival order cannot mix
//! worlds. No countdown, reset message or remembered transition flag advances a client world.

use bevy::ecs::query::QuerySingleError;
use bevy::prelude::*;
use lightyear::prelude::ReplicationSystems;

use super::battle::BattleState;
use crate::sky::Sky;
use crate::world::{CurrentWorld, WorldGeneration, relight::Relight};

/// Who has had the world standing on this client, and so whether it is still as built. Only a
/// selected Battle marks it: records and pieces wait for [`CurrentWorld`], and no tank or round
/// reaches a client before the Battle its server spawned at startup.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
enum BuiltWorld {
    /// Nobody: startup built it.
    #[default]
    Unused,
    /// The Battle last selected, on this link or an earlier one. Its authority entity distinguishes
    /// reconnects to servers whose Battle numbers happen to coincide.
    Battle { authority: Entity, number: u32 },
}

/// The authority always has a selected generation; only a replica can await one. The Battle
/// installation inserts it from the Battle it spawns, so a publisher mounted without a Battle has
/// no generation to tag its records with and fails at its constructor (a bug outcome).
#[derive(Resource)]
pub(super) struct AuthorityWorld(pub(super) WorldGeneration);

#[derive(Resource, Default)]
struct WorldConstructors(Vec<fn(&mut World)>);

/// Register each environment subsystem once for both startup and subsequent construction.
/// Constructors spawn separate generation-tagged wire roots; the boundary retires those roots.
pub(super) fn register_constructor(app: &mut App, construct: fn(&mut World)) {
    if !app.world().contains_resource::<WorldConstructors>() {
        app.init_resource::<WorldConstructors>()
            .add_systems(Startup, construct_records);
    }
    app.world_mut()
        .resource_mut::<WorldConstructors>()
        .0
        .push(construct);
}

fn construct_records(world: &mut World) {
    let Some(constructors) = world.get_resource::<WorldConstructors>() else {
        // A composition without replicated environment subsystems has no record constructors.
        return;
    };
    let constructors = constructors.0.clone();
    for construct in constructors {
        construct(world);
    }
}

pub(super) fn install_client(app: &mut App) {
    app.insert_resource(CurrentWorld(None))
        .init_resource::<BuiltWorld>()
        .add_systems(PreUpdate, follow_battle.after(ReplicationSystems::Receive))
        .add_systems(
            PostUpdate,
            hide_other_worlds
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        );
}

fn follow_battle(world: &mut World, mut relight: Local<Relight>) {
    relight.a_frame_on();
    let (authority, battle) = match world.query::<(Entity, &BattleState)>().single(world) {
        Ok((entity, battle)) => (entity, *battle),
        Err(QuerySingleError::NoEntities(_)) => {
            // Before the first Battle and between links. A ledger may arrive first, including on
            // reconnect: with no world selected, it waits.
            world.resource_mut::<CurrentWorld>().0 = None;
            return;
        }
        Err(QuerySingleError::MultipleEntities(_)) => {
            panic!("a client has one active authority Battle after replication receive")
        }
    };
    let number = battle.number;
    let selected = BuiltWorld::Battle { authority, number };
    let had = std::mem::replace(&mut *world.resource_mut::<BuiltWorld>(), selected);
    if had != selected {
        world.insert_resource(CurrentWorld(Some(WorldGeneration(number))));
        match had {
            BuiltWorld::Unused => {}
            BuiltWorld::Battle { .. } => crate::world::reconstruct(world),
        }
    }
    // A client that draws nothing has no sky.
    if world.contains_resource::<Sky>() {
        let [now, soon] = [battle.sky, battle.coming_sky()].map(Sky::of);
        relight.follow(world, now, soon);
    }
}

/// Called in the same command flush as the authority's next Battle, which always follows a played
/// one: the first takes the startup world and never comes here. New ledger entities start new diff
/// histories, so no acknowledged append cursor can span two worlds.
pub(super) fn start_next(world: &mut World, number: u32) {
    let old: Vec<_> = world
        // Generation-tagged wire roots share the world's boundary lifetime.
        .query_filtered::<Entity, With<WorldGeneration>>()
        .iter(world)
        .collect();
    for entity in old {
        assert!(
            world.despawn(entity),
            "authority generation-tagged wire entities are separate roots"
        );
    }
    world.insert_resource(AuthorityWorld(WorldGeneration(number)));
    crate::world::reconstruct(world);
    construct_records(world);
}

/// Retired carriers can outlive the phase packet in flight. They keep their replication identity
/// until authority despawn arrives, but never draw against another world's construction.
fn hide_other_worlds(
    generation: Res<CurrentWorld>,
    mut carriers: Query<
        (
            &WorldGeneration,
            &mut Visibility,
            Has<crate::construction::breakage::Piece>,
        ),
        With<super::debris_stress::DebrisPose>,
    >,
) {
    for (belongs, mut visibility, construction) in &mut carriers {
        if Some(*belongs) != generation.0 {
            visibility.set_if_neq(Visibility::Hidden);
        } else if !construction {
            // Construction membership owns its visibility; a diagnostic carrier follows its pose.
            visibility.set_if_neq(Visibility::Inherited);
        }
    }
}

#[cfg(test)]
mod tests;
