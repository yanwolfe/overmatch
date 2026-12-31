//! Server-side combat disclosure policy: which facts of a tank only its own player gets.

use bevy::prelude::*;
use bevy_replicon::prelude::{
    AppVisibilityExt, AuthorizedClient, SingleComponent, VisibilityFilter,
};
use serde::{Deserialize, Serialize};

use super::protocol::NetCrew;
use crate::damage::KnockoutHit;
use crate::tank::{WeaponFuzes, WeaponGate};
use crate::track::sim::{DriveSignal, TankTransmission};

/// Owner-private admission and independent pick feedback. A refusal keeps the accepted point
/// and any automatic request; the wire carries meaning, never UI text.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct RespawnState {
    pub waiting: bool,
    pub pick_refusal: Option<SpawnPickRefusal>,
}

/// Why an outside map choice was refused; admission and the accepted destination are unaffected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum SpawnPickRefusal {
    NonFinite,
    NoClearGround,
}

/// Shows [`RespawnState`] to the player it answers, and to nobody else. A filter of its own, which
/// comes and goes with the state while [`CombatDisclosure`] stays on the tank: replicon panics on a
/// component removed in the tick its filter hides it from a client that has it, so the two must
/// leave in one removal.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[component(immutable)]
pub(super) struct RespawnDisclosure {
    owner: Entity,
}

impl RespawnDisclosure {
    pub(super) const fn to(owner: Entity) -> Self {
        Self { owner }
    }
}

impl VisibilityFilter for RespawnDisclosure {
    type ClientComponent = AuthorizedClient;
    type Scope = SingleComponent<RespawnState>;

    fn is_visible(&self, client: Entity, authorized: Option<&AuthorizedClient>) -> bool {
        authorized.is_some() && self.owner == client
    }
}

/// Immutable policy attached at tank spawn, and replaced by [`Self::hidden`] when the tank's player
/// parts from it. It exposes the replicated internal snapshots (`NetCrew`, `WeaponGate`,
/// `WeaponFuzes`, `TankTransmission`, `DriveSignal`) and which record shows its knockout
/// (`KnockoutHit`) only to `owner`; what every client needs of the drivetrain rides public
/// `EngineRun` and `TrackDrive`.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[component(immutable)]
pub(super) struct CombatDisclosure {
    pub(super) owner: Option<Entity>,
}

impl CombatDisclosure {
    pub(super) const fn owner(owner: Entity) -> Self {
        Self { owner: Some(owner) }
    }

    pub(super) const fn hidden() -> Self {
        Self { owner: None }
    }
}

impl VisibilityFilter for CombatDisclosure {
    type ClientComponent = AuthorizedClient;
    type Scope = (
        NetCrew,
        WeaponGate,
        WeaponFuzes,
        TankTransmission,
        DriveSignal,
        KnockoutHit,
    );

    fn is_visible(&self, client: Entity, authorized: Option<&AuthorizedClient>) -> bool {
        authorized.is_some() && self.owner == Some(client)
    }
}

/// Registers the authority-only disclosure policies. The server's player and bot spawns attach the
/// filters in the initial replicated bundle.
pub(super) fn install_server(app: &mut App) {
    app.add_visibility_filter::<CombatDisclosure>()
        .add_visibility_filter::<RespawnDisclosure>();
}

#[cfg(test)]
mod tests {
    use bevy_replicon::prelude::VisibilityFilter;
    use lightyear::prelude::client::Remote;

    use super::*;

    /// Private combat state is visible only to the owner's authorized link; the ownerless bot
    /// policy shows it to nobody.
    #[test]
    fn owner_disclosure_requires_the_authorized_owner_link() {
        let owner = Entity::from_raw_u32(4).unwrap();
        let observer = Entity::from_raw_u32(5).unwrap();
        let disclosure = CombatDisclosure::owner(owner);
        let authorized = AuthorizedClient;

        assert!(disclosure.is_visible(owner, Some(&authorized)));
        assert!(!disclosure.is_visible(observer, Some(&authorized)));
        assert!(!disclosure.is_visible(owner, None));
        assert!(!CombatDisclosure::hidden().is_visible(owner, Some(&authorized)));
    }

    /// The owner-only scope through replicon's own send path: one tank root replicated to its owner
    /// and to one other client. The owner receives every scoped component; the other client
    /// receives the public crank speed and none of the scoped state. Dropping a component from
    /// either filter's `Scope` hands it to the non-owner and fails here. The game's
    /// damage model includes module repair progress in this owner-only combat snapshot.
    #[test]
    fn scoped_drivetrain_state_reaches_only_the_owner() {
        use bevy::state::app::StatesPlugin;
        use bevy_replicon::prelude::{AppRuleExt, Replicated, RepliconPlugins, ServerPlugin};
        use bevy_replicon::test_app::{ServerTestAppExt, TestClientEntity};

        use crate::track::sim::EngineRun;

        let mut server = App::new();
        let mut owner = App::new();
        let mut other = App::new();
        for app in [&mut server, &mut owner, &mut other] {
            app.add_plugins((
                MinimalPlugins,
                StatesPlugin,
                RepliconPlugins.set(ServerPlugin::new(PostUpdate)),
            ))
            .replicate::<TankTransmission>()
            .replicate::<DriveSignal>()
            .replicate::<NetCrew>()
            .replicate::<RespawnState>()
            .replicate::<KnockoutHit>()
            .replicate::<EngineRun>();
        }
        install_server(&mut server);
        for app in [&mut server, &mut owner, &mut other] {
            app.finish();
        }
        server.connect_client(&mut owner);
        server.connect_client(&mut other);
        let owner_link = **owner.world().resource::<TestClientEntity>();

        let transmission = TankTransmission::from_spec(&crate::track::drive_fixture::lab_tp());
        let signal = DriveSignal {
            throttle: 0.5,
            steer: -0.25,
        };
        let repair_snapshot = NetCrew {
            volumes: vec![super::super::protocol::VolumeSnapshot {
                held: 0,
                crew: None,
                repair: Some(0.25),
            }],
            swap: None,
        };
        let hit = KnockoutHit {
            shot: crate::ShotId {
                combatant: crate::CombatantId(7),
                weapon: 0,
                fire_tick: 1200,
            },
            encounter: 1,
        };
        let tank = server
            .world_mut()
            .spawn((
                Replicated,
                repair_snapshot.clone(),
                RespawnState {
                    waiting: true,
                    pick_refusal: None,
                },
                CombatDisclosure::owner(owner_link),
                RespawnDisclosure::to(owner_link),
                transmission,
                signal,
                EngineRun::at_rpm(712),
            ))
            .id();
        // The knockout names its record on a tank the clients have long had.
        for late in [None, Some(hit)] {
            if let Some(hit) = late {
                server.world_mut().entity_mut(tank).insert(hit);
            }
            server.update();
            for client in [&mut owner, &mut other] {
                server.exchange_with_client(client);
                client.update();
            }
        }

        let received = |app: &mut App| {
            let world = app.world_mut();
            let mut query = world.query_filtered::<(
                Option<&TankTransmission>,
                Option<&DriveSignal>,
                Option<&EngineRun>,
                Option<&NetCrew>,
            ), With<Remote>>();
            let rows: Vec<_> = query
                .iter(world)
                .map(|(transmission, signal, rpm, crew)| {
                    (
                        transmission.copied(),
                        signal.copied(),
                        rpm.copied(),
                        crew.cloned(),
                    )
                })
                .collect();
            assert_eq!(rows.len(), 1, "the tank root replicates to every client");
            rows[0].clone()
        };
        assert_eq!(
            received(&mut owner),
            (
                Some(transmission),
                Some(signal),
                Some(EngineRun::at_rpm(712)),
                Some(repair_snapshot)
            ),
            "the owner receives the transmission, the drive signal and the public rpm"
        );
        assert_eq!(
            received(&mut other),
            (None, None, Some(EngineRun::at_rpm(712)), None),
            "another client receives the public rpm, never the transmission or the drive signal"
        );
        assert_eq!(
            owner
                .world_mut()
                .query::<&RespawnState>()
                .single(owner.world())
                .unwrap(),
            &RespawnState {
                waiting: true,
                pick_refusal: None
            }
        );
        assert_eq!(
            other
                .world_mut()
                .query::<&RespawnState>()
                .iter(other.world())
                .count(),
            0,
            "respawn admission is owner-private through the actual send path"
        );
        let named = |app: &mut App| -> Vec<KnockoutHit> {
            let mut query = app.world_mut().query::<&KnockoutHit>();
            query.iter(app.world()).copied().collect()
        };
        assert_eq!(named(&mut owner), [hit], "the owner learns which record");
        assert!(named(&mut other).is_empty(), "nobody else does");
    }
}
