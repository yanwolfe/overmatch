//! What a player brings to a match: a tank and its shells. The client states it as each connection
//! opens; the server admits one per link, for as long as the link lasts, so it carries into the
//! link's next Battle. A link with a [`Loadout`] plays, and one without is only connected.

use bevy::prelude::*;
use lightyear::prelude::{Client, Connected, MessageReceiver, MessageSender};
use serde::{Deserialize, Serialize};

use super::JoinRefusal;
use crate::battle_mode::Lineup;
use crate::garage::Garage;
use crate::kind::Kind;
use crate::net::client::RefusalHandling;
use crate::net::matchmaking::ServerGone;
use crate::net::protocol::SpawnChannel;
use crate::tank::shell_load::{LoadFault, ShellLoad};

/// The tank a player brings, by its [`Kind::place`], and its [`ShellLoad`].
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub(in crate::net) struct JoinBattle {
    tank: u8,
    shells: Vec<u16>,
}

impl JoinBattle {
    pub(in crate::net) fn bringing(kind: &Kind, load: &ShellLoad) -> Self {
        Self {
            tank: kind.place(),
            shells: load.counts().to_vec(),
        }
    }
}

/// The server's answer to what it does not admit.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::net) enum LoadoutRefusal {
    /// Its lineup holds no tank at the place stated.
    Tank(u8),
    /// The tank stated does not take those shells.
    Shells(LoadFault),
}

impl std::fmt::Display for LoadoutRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tank(place) => write!(f, "the lineup holds no tank at place {place}"),
            Self::Shells(fault) => write!(f, "the tank does not take its shells: {fault}"),
        }
    }
}

/// On a server's link: what its player brings, admitted against the lineup and the tank's sheet.
#[derive(Component)]
#[component(immutable)]
pub(in crate::net) struct Loadout {
    kind: Kind,
    shells: ShellLoad,
}

impl Loadout {
    pub(in crate::net) fn admit(
        stated: JoinBattle,
        lineup: &Lineup,
    ) -> Result<Self, LoadoutRefusal> {
        let JoinBattle { tank, shells } = stated;
        let kind = lineup.at_place(tank).ok_or(LoadoutRefusal::Tank(tank))?;
        let shells = ShellLoad::admit(shells, kind.sheet()).map_err(LoadoutRefusal::Shells)?;
        Ok(Self {
            kind: kind.share(),
            shells,
        })
    }

    /// The same for a spawn that waits for its commit.
    pub(in crate::net) fn share(&self) -> Self {
        Self {
            kind: self.kind.share(),
            shells: self.shells.clone(),
        }
    }

    pub(in crate::net) fn shells(&self) -> &ShellLoad {
        &self.shells
    }

    pub(in crate::net) fn kind(&self) -> &Kind {
        &self.kind
    }
}

/// The client's side. Requires the connection lifecycle and, once it connects, a [`Garage`].
pub(in crate::net) fn install_client(app: &mut App) {
    app.add_observer(state_loadout)
        .add_systems(Update, read_refusal.before(RefusalHandling));
}

/// A reconnect is a new link to the server, so every connection states it again.
fn state_loadout(
    connected: On<Add<Connected>>,
    garage: Res<Garage>,
    mut links: Query<&mut MessageSender<JoinBattle>, With<Client>>,
) {
    links
        .get_mut(connected.entity)
        .expect("a client connects on its link alone, which can send every message it registers")
        .send::<SpawnChannel>(JoinBattle::bringing(garage.tank(), garage.shells()));
}

fn read_refusal(
    mut links: Query<&mut MessageReceiver<LoadoutRefusal>, With<Client>>,
    mut gone: MessageWriter<ServerGone>,
) {
    for mut receiver in &mut links {
        for refusal in receiver.receive() {
            warn!("client: refused by the server: {refusal}");
            gone.write(ServerGone::Admission(JoinRefusal::Loadout));
        }
    }
}

#[cfg(test)]
impl JoinBattle {
    /// The same tank with `shells`, which a peer may state as it likes.
    pub(in crate::net) fn with_shells(self, shells: Vec<u16>) -> Self {
        Self { shells, ..self }
    }
}

#[cfg(test)]
impl Loadout {
    /// A player bringing `kind` and its usual shells, for a test whose link states nothing.
    pub(in crate::net) fn of(kind: &Kind) -> Self {
        Self {
            kind: kind.share(),
            shells: ShellLoad::usual(kind.sheet()),
        }
    }
}

/// Every link brings the fixture kind as it connects, for a server whose test clients state nothing.
#[cfg(test)]
pub(in crate::net) fn bring_fixture(connected: On<Add<Connected>>, mut commands: Commands) {
    commands
        .entity(connected.entity)
        .insert(Loadout::of(crate::kind::fixture()));
}
