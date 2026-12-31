//! What a client takes of a tank off the wire: first its kind, then the state only a tank of that
//! kind can be in. Each is admitted before interpolation or a view reads it, and a refusal ends the
//! match with its cause.

use bevy::prelude::*;
use bevy_replicon::bytes::{Buf, Bytes};
use bevy_replicon::postcard_utils::{from_buf, to_extend_mut};
use bevy_replicon::prelude::{ClientSystems, EntityStorageCtx, ReplicationStorage, RuleFns};
use bevy_replicon::shared::replication::registry::ctx::{SerializeCtx, WriteCtx};
use bevy_replicon::shared::replication::registry::rule_fns::default_serialize;

use super::matchmaking::ServerGone;
use super::protocol::{NetTank, ServoAngles, ServoAnglesError, ServoAnglesWire};
use crate::battle_mode::Lineup;
use crate::kind::Kind;
use crate::kind::livery::{TurretNumber, WornPaint};
use crate::tank::WeaponFuzes;
use crate::tank::loading::{ForeignGate, WeaponGate};
use crate::track::sim::TankTransmission;
use crate::track::transmission::ForeignState;

/// Above every other rule's priority, which is its component count. Replicon writes and reads one
/// entity's components in falling rule priority, so a tank's kind is held before its state is read.
pub(super) const KIND_FIRST: usize = usize::MAX;

/// Why a tank the server sent is none this game can field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TankRefusal {
    /// The bytes of `part` are no such value.
    Unreadable {
        part: &'static str,
        error: postcard::Error,
    },
    /// No kind of the lineup has the place the server states. The handshake holds both peers to one
    /// lineup, so the server is at fault.
    NotFielded {
        place: u8,
    },
    /// The server states another kind for a tank that has one.
    Rekinded {
        held: u8,
        sent: u8,
    },
    /// `part` came for an entity whose kind the server has not stated.
    Kindless {
        part: &'static str,
    },
    Servos(ServoAnglesError),
    Transmission(ForeignState),
    Weapons(ForeignGate),
    /// The tank's livery has no paint at `place`.
    Paint {
        place: u8,
    },
}

impl std::fmt::Display for TankRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreadable { part, error } => {
                write!(f, "Server sent an unreadable tank {part}: {error}")
            }
            Self::NotFielded { place } => write!(
                f,
                "Server sent a tank of kind {}, which this Battle does not field",
                u16::from(*place) + 1
            ),
            Self::Rekinded { held, sent } => write!(
                f,
                "Server changed a tank of kind {} to kind {}",
                u16::from(*held) + 1,
                u16::from(*sent) + 1
            ),
            Self::Kindless { part } => {
                write!(f, "Server sent a tank's {part} before the tank's kind")
            }
            Self::Servos(refusal) => refusal.fmt(f),
            Self::Transmission(foreign) => write!(f, "Server sent a tank {foreign}"),
            Self::Weapons(foreign) => write!(f, "Server sent a tank {foreign}"),
            Self::Paint { place } => write!(
                f,
                "Server sent a tank in paint {}, which its livery does not have",
                u16::from(*place) + 1
            ),
        }
    }
}

impl std::error::Error for TankRefusal {}

pub(super) fn install(app: &mut App) {
    if !app.is_plugin_added::<bevy_replicon::client::ClientPlugin>() {
        return;
    }
    app.init_resource::<ReplicationStorage>()
        .add_message::<ServerGone>()
        .add_systems(
            PreUpdate,
            (
                publish_lineup
                    .before(ClientSystems::Receive)
                    .run_if(resource_added::<Lineup>),
                refuse_tank.after(ClientSystems::Receive),
            ),
        );
}

/// A read function reaches Replicon's storage and no resource, so the lineup is shared into it.
fn publish_lineup(lineup: Res<Lineup>, mut storage: ResMut<ReplicationStorage>) {
    storage.global.insert(lineup.share());
}

/// The kind as its place among the shipped ones, which the handshake holds both peers to.
pub(super) fn kind() -> RuleFns<Kind> {
    RuleFns::new(write_kind, read_kind)
}

fn write_kind(_: &mut SerializeCtx, kind: &Kind, message: &mut Vec<u8>) -> Result {
    to_extend_mut(&kind.place(), message)?;
    Ok(())
}

fn read_kind(ctx: &mut WriteCtx, message: &mut Bytes) -> Result<Kind> {
    let kind = part(message, "kind").and_then(|place| admit_kind(ctx, place));
    let kind = keep_refusal(ctx, kind)?;
    // Held for this entity until it leaves: what the reads below admit against.
    ctx.insert(kind.share());
    Ok(kind)
}

/// A kind of this game's lineup, and the one the tank has had since it came: its body was built
/// from it.
fn admit_kind(ctx: &WriteCtx, place: u8) -> Result<Kind, TankRefusal> {
    let lineup = (ctx.storage.global.get::<Lineup>())
        .expect("the lineup is made as the app is composed and shared before the first receive");
    let kind = (lineup.at_place(place)).ok_or(TankRefusal::NotFielded { place })?;
    match ctx.get::<Kind>().map(Kind::place) {
        Some(held) if held != place => Err(TankRefusal::Rekinded { held, sent: place }),
        _ => Ok(kind.share()),
    }
}

/// The root's identity, refused without a kind: no client holds a tank of none.
pub(super) fn identity() -> RuleFns<NetTank> {
    RuleFns::new(default_serialize, |ctx, message| {
        let tank = kind_of(ctx, "identity").and_then(|_| part(message, "identity"));
        keep_refusal(ctx, tank)
    })
}

pub(super) fn paint() -> RuleFns<WornPaint> {
    RuleFns::new(default_serialize, |ctx, message| {
        let paint = kind_of(ctx, "paint").and_then(|kind| {
            let worn: WornPaint = part(message, "paint")?;
            (kind.livery().paint(worn)).ok_or(TankRefusal::Paint { place: worn.0 })?;
            Ok(worn)
        });
        keep_refusal(ctx, paint)
    })
}

pub(super) fn number() -> RuleFns<TurretNumber> {
    RuleFns::new(default_serialize, |ctx, message| {
        let number = part(message, "turret number");
        keep_refusal(ctx, number)
    })
}

pub(super) fn servo_angles() -> RuleFns<ServoAngles> {
    RuleFns::new(default_serialize, |ctx, message| {
        let pose = kind_of(ctx, "servo angles")
            .and_then(|kind| admit_servos(message, kind.body().servo_travel_limits()));
        keep_refusal(ctx, pose)
    })
}

pub(super) fn transmission() -> RuleFns<TankTransmission> {
    RuleFns::new(default_serialize, |ctx, message| {
        let state = kind_of(ctx, "transmission").and_then(|kind| {
            let state: TankTransmission = part(message, "transmission")?;
            (kind.drivetrain().trans().admit_state(&state.0)).map_err(TankRefusal::Transmission)?;
            Ok(state)
        });
        keep_refusal(ctx, state)
    })
}

pub(super) fn weapon_gate() -> RuleFns<WeaponGate> {
    RuleFns::new(default_serialize, |ctx, message| {
        let gate = kind_of(ctx, "weapon gate").and_then(|kind| {
            let gate: WeaponGate = part(message, "weapon gate")?;
            (gate.admit(kind.body().weapons(), kind.sheet().spare_rounds()))
                .map_err(TankRefusal::Weapons)?;
            Ok(gate)
        });
        keep_refusal(ctx, gate)
    })
}

pub(super) fn weapon_fuzes() -> RuleFns<WeaponFuzes> {
    RuleFns::new(default_serialize, |ctx, message| {
        let fuzes = kind_of(ctx, "weapon fuzes").and_then(|kind| {
            let fuzes: WeaponFuzes = part(message, "weapon fuzes")?;
            (fuzes.admit(kind.body().weapons())).map_err(TankRefusal::Weapons)?;
            Ok(fuzes)
        });
        keep_refusal(ctx, fuzes)
    })
}

fn kind_of<'a>(ctx: &'a WriteCtx, part: &'static str) -> Result<&'a Kind, TankRefusal> {
    ctx.get::<Kind>().ok_or(TankRefusal::Kindless { part })
}

fn part<T: serde::de::DeserializeOwned>(
    message: &mut impl Buf,
    part: &'static str,
) -> Result<T, TankRefusal> {
    from_buf(message).map_err(|error| TankRefusal::Unreadable { part, error })
}

/// Limited angles stay inside their authored stops; continuous angles are finite unwrapped f32
/// travel (`advance_servo` accumulates rather than wrapping at a full turn).
fn admit_servos(
    message: &mut impl Buf,
    limits: impl ExactSizeIterator<Item = Option<(f32, f32)>>,
) -> Result<ServoAngles, TankRefusal> {
    let wire: ServoAnglesWire = part(message, "servo angles")?;
    let pose = ServoAngles::try_from(wire).map_err(TankRefusal::Servos)?;
    if pose.0.len() != limits.len() {
        return Err(TankRefusal::Servos(ServoAnglesError::Count {
            expected: limits.len(),
            received: pose.0.len(),
        }));
    }
    for (slot, (angle, limits)) in pose.0.iter().zip(limits).enumerate() {
        if limits.is_some_and(|(min, max)| !(min..=max).contains(angle)) {
            return Err(TankRefusal::Servos(ServoAnglesError::OutOfTravel { slot }));
        }
    }
    Ok(pose)
}

/// Keep the first refusal for [`refuse_tank`]: Replicon drops the message and only logs why.
fn keep_refusal<T>(ctx: &mut WriteCtx, read: Result<T, TankRefusal>) -> Result<T> {
    read.map_err(|refusal| {
        ctx.storage.global.get_or_init(|| refusal.clone());
        refusal.into()
    })
}

fn refuse_tank(mut storage: ResMut<ReplicationStorage>, mut gone: MessageWriter<ServerGone>) {
    // No refusal is the normal state of a valid stream.
    if let Some(refusal) = storage.global.remove::<TankRefusal>() {
        warn!("client: refusing the server's tank: {refusal}");
        gone.write(ServerGone::Tank(refusal));
    }
}

#[cfg(test)]
mod tests;
