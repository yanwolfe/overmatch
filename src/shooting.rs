//! The game's damage model: the player's gun control: fire per each weapon's [`FireCycle`] (a
//! `Single`'s click → the shell in the gun; an `Automatic`'s held trigger → cyclic fire off a
//! finite belt), the crew's work on the weapons (`tank::loading`), raising a
//! `ballistics::FireShell` per round, and recoil the barrel. The trajectory itself lives in
//! `ballistics` — this module owns only what makes it the *player's* gun. The armor sandbox drives
//! the same `FireShell` from its free-fly camera instead.

use std::cell::LazyCell;

use avian3d::prelude::{
    Collider, CollisionLayers, Forces, Position, ReadRigidBodyForces, RigidBodyColliders, Rotation,
};
use bevy::prelude::*;

mod birth;
pub(crate) use birth::outside_source;

use crate::ballistics::{FireShell, ShotSource};
use crate::command::{ConsumeCommandEdges, TankCommand};
use crate::damage::{
    CrewAtWork, TankVolumes, VolumeFacets, live_quality, part_facts, requirement_met,
    requirement_rate,
};
use crate::sim_tick::{SIM_STEP, TickSpan};
use crate::spec::{BlockSpec, FireCycle, RecoilSpec, Trigger};
use crate::state::{AppState, GameplaySet, SimPhase};
use crate::tank::loading::OF_ITS_CYCLE;
use crate::tank::{
    Muzzle, Tank, TankRoot, TankSim, Weapon, WeaponFuzes, WeaponGate, WeaponGateState, WeaponIndex,
    WeaponSlots, rig_world_pose,
};
use crate::track::sim::apply_explicit_impulse;

pub(crate) const SHOOTING_RON: &str = include_str!("../assets/shooting.ron");

/// `assets/shooting.ron`: what every gun shares, whatever the tank.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ShootingLaw {
    recoil_scale: crate::provenance::Sourced<f32>,
    pub(crate) loading: crate::tank::loading::LoadingLaw,
}

pub(crate) fn law() -> &'static ShootingLaw {
    static LAW: std::sync::LazyLock<ShootingLaw> = std::sync::LazyLock::new(|| {
        let law: ShootingLaw =
            crate::provenance::from_shipped_str("assets/shooting.ron", SHOOTING_RON)
                .unwrap_or_else(|error| panic!("{error}; fix the guns' shared law"));
        assert!(
            law.recoil_scale.0.is_finite() && law.recoil_scale.0 > 0.0,
            "assets/shooting.ron: recoil_scale must be finite and positive; fix the taste"
        );
        law
    });
    &LAW
}

/// THE single expression of the recoil reaction a fired round puts on its hull: the shell's
/// momentum, opposite the bore. Applied at the muzzle point by [`fire`] (the derive-the-consequence
/// doctrine, ADR-0016; the same rule [`kick_recoil`] states for the barrel).
pub(crate) fn recoil_impulse(bore: Dir3, mass: f32, speed: f32) -> Vec3 {
    bore * (-mass * speed * law().recoil_scale.0)
}

/// Procedural barrel recoil CONFIG: the damped-spring tuning, the recoil stop + the barrel's rest
/// (battery) position, built during complete tank construction from the weapon's `recoil` spec and
/// barrel node's authored translation — spawn-time data, not a bind-time transform capture. The
/// recoil STATE (offset/velocity) is sim truth — the muzzle rides the barrel — and lives
/// root-resident in `TankSim::weapons` (see `TankSim`), keyed by the barrel's `WeaponIndex`. The
/// translational cousin of `Servo`.
#[derive(Component, Clone, Copy)]
pub(crate) struct RecoilParams {
    pub(crate) rest: Vec3,
    pub(crate) spring: RecoilSpec,
}

/// Which way a barrel goes back, in its parent's frame: along the bore.
pub(crate) const BACK: Vec3 = Vec3::Z;

impl RecoilParams {
    /// How far back from battery the barrel, whose node is at `node`, stands (m).
    pub(crate) fn back(&self, node: &Transform) -> f32 {
        (node.translation - self.rest).dot(BACK)
    }
}

/// Where a gun's breech block stands, on the block's own node; built with the tank from the sheet's
/// [`BlockSpec`]. The game's damage model: a round meets the block where it stands.
#[derive(Component, Clone, Copy)]
pub(crate) struct BreechBlock {
    shut: Vec3,
    open: Vec3,
}

impl BreechBlock {
    /// `shut` is the node's authored place.
    pub(crate) fn new(shut: Vec3, block: &BlockSpec) -> Self {
        let open = shut + block.opens.0;
        Self { shut, open }
    }

    pub(crate) fn stands(&self, open: bool) -> Vec3 {
        if open { self.open } else { self.shut }
    }

    /// Whether the block, whose node is at `node`, stands open.
    pub(crate) fn is_open(&self, node: &Transform) -> bool {
        node.translation == self.open
    }
}

/// THE single expression of how a fired weapon kicks its barrel: add `weapon`'s `recoil.kick` to
/// slot `slot`'s recoil velocity in `sim`. Owns the WHOLE decision — a weapon with no `recoil` spec
/// (a coax) or no `barrel` node kicks nothing. `slot` is the firing weapon's own [`WeaponIndex`]
/// on this machine's rig (the remote applier finds that muzzle first), so it indexes
/// `sim.weapons`. Both the local shooter ([`fire`], this module) and the remote-recoil
/// applier (`net::client::apply_pending_recoil_kicks`) pass `(sim, slot, weapon)` and are IDENTICAL
/// by construction: "how a shot recoils the gun" is one implementation, not two that agree today
/// (the derive-the-consequence doctrine, ADR-0016 — a derive that branches differently per end is
/// two implementations).
///
/// The `barrel` gate lives HERE, not at the call sites, and is load-bearing: `apply_recoil` only
/// steps slots that have `RecoilParams`, which tank construction installs on the barrel node — so a
/// kick on a barrel-less slot would land in `recoil_velocity` and NEVER decay, accumulating without
/// bound in `TankSim` state, shot after shot. Gating in one place makes that unreachable on both
/// ends.
pub(crate) fn kick_recoil(sim: &mut TankSim, slot: usize, weapon: &Weapon) {
    // No barrel node to recoil (no `RecoilParams`, so `apply_recoil` never springs it back), or a
    // recoil-less weapon — either way, no kick.
    let (Some(_), Some(recoil)) = (weapon.barrel, weapon.recoil.as_ref()) else {
        return;
    };
    sim.weapons
        .get_mut(slot)
        .expect(SLOT_IN_SIM)
        .recoil_velocity += recoil.kick;
}

/// Whether the `rounds_fired`-th round a belt-fed gun fires, counted from 0 over all its belts, is
/// a tracer: every `tracer_every`-th is, `0` = never. A `Single`'s round always traces. The
/// authority publishes the resulting tracer fact with the shot.
pub(crate) fn tracer_round(rounds_fired: u32, tracer_every: u32) -> bool {
    // The `!= 0` guard both encodes the "never" belt and short-circuits before `is_multiple_of(0)`.
    tracer_every != 0 && rounds_fired.is_multiple_of(tracer_every)
}

pub fn plugin(app: &mut App) {
    law();
    // The gun is sim: readiness and firing run on the fixed clock, driven by each tank's
    // `TankCommand`. `fire` and the crew's picks consume its edges, so they precede edge clearing,
    // and the picks follow `fire`: a shot in their tick fires the round chambered before them. All
    // three are the authority's: a client reads the state it is sent.
    //
    // `SimPhase` owns the cross-feature order: the hull's impulse lands before the physics step,
    // whose belts' pass (`crate::track::contact`) reads the kicked velocity, and recoil springs
    // the barrel's new kick in the same tick.
    app.init_resource::<crate::WeaponClock>()
        .add_systems(
            FixedLast,
            advance_weapon_clock
                .run_if(in_state(AppState::Playing))
                .run_if(not(resource_exists::<crate::PublishedWeaponClock>)),
        )
        .add_systems(
            FixedUpdate,
            (
                (work_weapons, fire, apply_picks)
                    .chain()
                    .run_if(not(resource_exists::<crate::ClientReplica>))
                    .in_set(SimPhase::WeaponFire)
                    .before(ConsumeCommandEdges),
                (apply_recoil, set_breech_blocks).in_set(SimPhase::Recoil),
            )
                .in_set(GameplaySet),
        );
}

/// Advance the local-only fallback clock after a completed fixed tick. Network compositions
/// publish the authority tick or client view tick before the next gameplay pass.
pub(crate) fn advance_weapon_clock(mut clock: ResMut<crate::WeaponClock>) {
    clock.0 = clock.0.after(TickSpan::ONE);
}

/// Why a weapon's [`TankRoot`] resolves: [`crate::tank`]'s assembly spawns every weapon under its
/// root in the root's own construction batch, and the root carries `Tank` (which requires its
/// `TankCommand`). Authority poses are spawn-complete; the client's monotonic view cursor
/// never revisits discarded pose history.
const WEAPON_ROOT_IS_A_TANK: &str =
    "a weapon's TankRoot names its live, posed tank, assembled with it in one construction batch";
const SLOT_IS_A_WEAPON: &str = "a tank's WeaponSlots names its muzzles, whose Weapon the same \
                                batch inserts";
/// Why a weapon's slot indexes its root's per-weapon state: `WeaponGate`, `WeaponFuzes` and
/// `TankSim::weapons` are each built from the spec's name-sorted weapons, the order that assigns
/// every `WeaponIndex`.
const SLOT_IN_GATE: &str = "a weapon's WeaponIndex indexes its root's WeaponGate slots";
const SLOT_IN_FUZES: &str = "a weapon's WeaponIndex indexes its root's WeaponFuzes slots";
const SLOT_IN_SIM: &str = "a weapon's WeaponIndex indexes its root's TankSim weapon slots";
const ROOT_HAS_GATE: &str = "an authority tank carries the WeaponGate and WeaponFuzes its \
                             construction batch built";
const ROOT_HAS_SIM: &str = "a weapon's root carries the TankSim built in its construction batch";

/// One tick of every crew's work on its weapons ([`WeaponGate::worked`]): each job goes on at the
/// rate its requirement is served, and waits where it is while nobody can do it.
/// Per-tank, not controlled-only: a tank keeps loading whether you are in it or not.
fn work_weapons(
    clock: Res<crate::WeaponClock>,
    mut tanks: Query<(&WeaponSlots, Option<&TankVolumes>, &mut WeaponGate), With<Tank>>,
    volumes: Query<VolumeFacets>,
    weapons: Query<&Weapon>,
) {
    tanks
        .par_iter_mut()
        .for_each(|(slots, tank_volumes, mut gate)| {
            let weapons: Vec<_> = (slots.0.iter())
                .map(|&muzzle| weapons.get(muzzle).expect(SLOT_IS_A_WEAPON))
                .collect();
            // Read when the first job asks for it: a tank with no work for its crew never does.
            let quality = LazyCell::new(|| {
                let own = tank_volumes.expect("a gun that asks for its crew has their volumes");
                part_facts(own, &volumes).quality
            });
            let mut crew = CrewAtWork::new(|part| live_quality(&quality, part));
            // Written only on a change: an unchanged gate must not replicate again.
            if let Some(next) = gate.worked(&weapons, clock.0, &mut crew) {
                *gate = next;
            }
        });
}

/// Fire each tank's weapons whose trigger its command holds this tick — THE one fire system, a
/// `match` on [`FireCycle`] per weapon, never per-mechanism systems (the schedule edges above are
/// determinism-load-bearing and must stay singular). `Trigger` is pure input ROUTING (which
/// command field the weapon reads); the input *semantics* come from the mode: a `Single` weapon
/// consumes a latched click edge (`fire_primary`-style, one tick per click), an `Automatic` reads
/// a held level and cycles at the gun's 60/rpm from a finite belt. Each weapon fires from its *own* muzzle
/// and ballistics, gated by its `fire` requirement and by having a round to fire — the gate lives
/// here in the sim, where the server will enforce it, not in the input path.
#[expect(
    clippy::too_many_arguments,
    reason = "the one fire system: tanks, volumes, weapons, sims, gates, bodies, hierarchy, net role and clocks"
)]
fn fire(
    tanks: Query<
        (
            &TankCommand,
            Option<&TankVolumes>,
            &Position,
            &Rotation,
            Option<&crate::CombatantId>,
        ),
        With<Tank>,
    >,
    volumes: Query<VolumeFacets>,
    weapons: Query<(Entity, &Weapon, &WeaponIndex, &TankRoot), With<Muzzle>>,
    mut sims: Query<&mut TankSim>,
    (mut gates, fuzes): (Query<&mut WeaponGate>, Query<&WeaponFuzes>),
    mut bodies: Query<Forces, With<Tank>>,
    attached: Query<&RigidBodyColliders>,
    proxies: Query<(Entity, &Collider, &CollisionLayers)>,
    parents: Query<&ChildOf>,
    locals: Query<&Transform>,
    // Present in a composed network app, where `net::protocol` republishes the `LocalTimeline`
    // before `GameplaySet`, so an attributed local FireShell is born with the identity that changes
    // its ballistic hold/keyframe behaviour; and in single-player, whose clock
    // (`damage_cam::delivery::offline_plugin`) keys the rounds its pen cam records explain.
    shot_clock: Option<Res<crate::ShotClock>>,
    weapon_clock: Res<crate::WeaponClock>,
    mut commands: Commands,
) {
    for (muzzle_entity, weapon, slot, root) in &weapons {
        let (command, tank_volumes, position, rotation, combatant) =
            tanks.get(root.0).expect(WEAPON_ROOT_IS_A_TANK);
        let triggered = match weapon.trigger {
            Trigger::Primary => command.fire_primary,
            Trigger::Secondary => command.fire_secondary,
        };
        let mut tank_gate = gates.get_mut(root.0).expect(ROOT_HAS_GATE);
        let state = tank_gate.weapons.get(slot.0).expect(SLOT_IN_GATE);
        let Some((loaded, leaves)) = state
            .chambered(weapon_clock.0)
            .filter(|_| triggered && requirement_met(tank_volumes, &weapon.fire, &volumes))
        else {
            continue;
        };
        // Whether a toggle after loading may apply to the chambered round is a gameplay question
        // still open.
        let picks =
            (fuzes.get(root.0).expect(ROOT_HAS_GATE).weapons.get(slot.0)).expect(SLOT_IN_FUZES);
        let fired = weapon
            .rounds
            .get(usize::from(loaded))
            .expect("a gate's kinds are its weapon's rounds: it is built from the same stowage")
            .in_mode(picks.mode(loaded))
            .expect("FuzePicks::toggled steps within the modes the round's fuze lists");

        // Tick-truth muzzle pose (`rig_world_pose`, never `GlobalTransform` — see its doc): the
        // muzzle decides where the shell goes, so it must be the pose the server's tick also
        // computes, not the render picture. The chain composes the servo angles (tick-truth in
        // the fixed loop) and the barrel's recoil offset (stepped in `FixedUpdate`).
        let (muzzle_position, muzzle_rotation) = rig_world_pose(
            muzzle_entity,
            root.0,
            position.0,
            rotation.0,
            &parents,
            &locals,
        )
        .expect("a muzzle's hierarchy reaches its root through nodes that each carry a Transform");
        let bore = Dir3::new(muzzle_rotation * Vec3::NEG_Z).expect(
            "a muzzle's tick pose composes finite unit rotations: the root's from the solver, the \
             rig's from validated servo and recoil state",
        );

        // Round bookkeeping: is THIS round a tracer, then advance the counter. A `Single`'s round
        // always traces (its visual is the shell scene, not a streak — `tracer_round` is belt
        // arithmetic and only the `Automatic` arm calls it). Decided from root-resident `TankSim`
        // state so the server and the client — which both run this `fire` and count their own
        // belts from 0 — agree on each round's tracer-ness. The flag rides FireShell → FireEvent
        // so remote clients match too (see `WeaponState::rounds_fired`).
        let tracer = {
            let mut sim = sims.get_mut(root.0).expect(ROOT_HAS_SIM);
            let state = sim.weapons.get_mut(slot.0).expect(SLOT_IN_SIM);
            let is_tracer = match &weapon.fire_cycle {
                FireCycle::Single(_) => true,
                FireCycle::Automatic { tracer_every, .. } => {
                    tracer_round(state.rounds_fired, *tracer_every)
                }
            };
            state.rounds_fired = state.rounds_fired.wrapping_add(1);
            is_tracer
        };

        // The identity belongs to the event, not a later post-spawn repair: `on_fire_shell`
        // includes it in the shell's initial bundle, so lifecycle observers and the first march
        // see the same keyed state. The load gate bounds every weapon slot to the wire's u8.
        let shot = shot_clock.as_ref().map(|clock| {
            let combatant = combatant.expect(
                "network tank fired without spawn-complete CombatantId; immutable sim state \
                 must be constructed with the authority root",
            );
            crate::ShotId {
                combatant: *combatant,
                weapon: u8::try_from(slot.0)
                    .expect("the tank load gate limits weapon slots to the wire's u8"),
                fire_tick: clock.0.raw(),
            }
        });
        // A client's replica body is `Static` (`net::rig`), with no solver state to read or to push.
        let hull = bodies.get_mut(root.0).ok();
        {
            let own = attached.get(root.0).expect(
                "a tank's collision proxies attach to its body in the flush that spawns it",
            );
            let shapes: Vec<_> = proxies
                .iter_many(own)
                .unwrapped()
                .filter(|(_, _, layers)| layers.memberships.has_all(crate::Layer::Vehicle))
                .map(|(entity, shape, _)| {
                    let (at, turn) =
                        rig_world_pose(entity, root.0, position.0, rotation.0, &parents, &locals)
                            .expect("a body's collider hangs under it, each link with a Transform");
                    (at, turn, shape)
                })
                .collect();
            let birth = outside_source(muzzle_position, bore, -weapon.bore_length, &shapes);
            // The hull carries its muzzle on until the round leaves: a client draws the flash and the
            // tracer's start against the hull of that moment.
            let carried = hull.as_ref().map_or(Vec3::ZERO, |hull| {
                hull.velocity_at_point(muzzle_position)
                    * (leaves.into.fraction() * SIM_STEP.dt_f64()) as f32
            });
            let event = FireShell {
                into_step: leaves.into,
                ..FireShell::of_round(
                    &fired,
                    birth + carried,
                    muzzle_position + carried,
                    bore,
                    weapon.fire_cycle.mechanism(),
                    tracer,
                    // The tank's root, slot and round: what every client needs to draw the round
                    // from its own copy of the weapon (`net::shot_transport`).
                    Some(ShotSource {
                        tank: root.0,
                        weapon: slot.0,
                        round: loaded,
                    }),
                    shot,
                )
            };
            commands.trigger(event);
        }
        // Kick the barrel back (root-resident recoil state); apply_recoil springs it home. The
        // shared `kick_recoil` owns the whole decision (barrel + recoil spec present, slot valid), so
        // this path and the opponent-view path (`net::client`) can't diverge on how a shot recoils.
        {
            kick_recoil(
                &mut sims.get_mut(root.0).expect(ROOT_HAS_SIM),
                slot.0,
                weapon,
            );
        }
        // Recoil reaction on the hull: the shell's momentum, opposite the bore, applied on the bore
        // axis. The line of action passes above the centre of mass, so the impulse-at-point also
        // pitches the nose up (gun climb), not just shoves the hull back. Each weapon kicks by its
        // own momentum, so the MGs barely register.
        if let Some(hull) = hull {
            let impulse = recoil_impulse(bore, fired.body.mass, fired.muzzle_speed);
            apply_explicit_impulse(hull, impulse, muzzle_position);
        }
        tank_gate.weapons[slot.0] =
            tank_gate.weapons[slot.0].fired(weapon, weapon_clock.0, |requirement| {
                requirement_rate(tank_volumes, requirement, &volumes)
            });
    }
}

/// Apply each tank's round pick ([`crate::tank::WeaponGateState::picked`]) and fuze toggle, which
/// steps the mode of the round the next load takes. A command that names no weapon or round of the
/// tank is the peer's mistake, refused and logged.
fn apply_picks(
    clock: Res<crate::WeaponClock>,
    mut tanks: Query<
        (
            Entity,
            &TankCommand,
            &WeaponSlots,
            Option<&TankVolumes>,
            &mut WeaponGate,
            &mut WeaponFuzes,
        ),
        With<Tank>,
    >,
    volumes: Query<VolumeFacets>,
    weapons: Query<&Weapon>,
) {
    for (tank, command, slots, tank_volumes, mut gate, mut fuzes) in &mut tanks {
        let armed = |slot: u8| {
            (slots.0.get(usize::from(slot)))
                .map(|&muzzle| weapons.get(muzzle).expect(SLOT_IS_A_WEAPON))
        };
        // Both are written only on a change: an unchanged one must not replicate again.
        if let Some(select) = command.select_round {
            let slot = usize::from(select.weapon);
            match armed(select.weapon) {
                Some(weapon) if usize::from(select.round) < weapon.rounds.len() => {
                    if let Some(next) =
                        gate.weapons[slot].picked(weapon, clock.0, select.round, |requirement| {
                            requirement_rate(tank_volumes, requirement, &volumes)
                        })
                    {
                        gate.weapons[slot] = next;
                    }
                }
                _ => warn!(%tank, ?select, "pick refused: the tank has no such weapon or round"),
            }
        }
        if let Some(weapon_slot) = command.toggle_fuze {
            let slot = usize::from(weapon_slot);
            match armed(weapon_slot) {
                Some(weapon) => {
                    let next = gate.weapons[slot].next();
                    if let Some(picks) = fuzes.weapons[slot].toggled(&weapon.rounds, next) {
                        fuzes.weapons[slot] = picks;
                    }
                }
                None => warn!(%tank, slot, "fuze toggle refused: the tank has no such weapon"),
            }
        }
    }
}

/// Step each recoiling barrel's damped spring (state root-resident in `TankSim::weapons`) and
/// write the barrel's node `Transform`.
fn apply_recoil(
    mut barrels: Query<(&mut Transform, &RecoilParams, &WeaponIndex, &TankRoot)>,
    mut sims: Query<&mut TankSim>,
    time: Res<Time>,
) {
    let dt = time.delta_secs();
    for (mut transform, params, slot, root) in &mut barrels {
        let mut sim = sims.get_mut(root.0).expect(ROOT_HAS_SIM);
        let state = sim.weapons.get_mut(slot.0).expect(SLOT_IN_SIM);
        (state.recoil_offset, state.recoil_velocity) =
            (params.spring).stepped(state.recoil_offset, state.recoil_velocity, dt);
        let translation = params.rest + BACK * state.recoil_offset;
        if transform.translation != translation {
            transform.translation = translation;
        }
    }
}

/// Stand each breech block as its gun has it: shut while a shell lies in the gun, open otherwise.
/// A client knows no other player's loading, so the block of a tank not its own stays as it was
/// built, shut; the record of a shot says how it stood ([`crate::damage_cam::Stance`]).
fn set_breech_blocks(
    // A block is no barrel, so this runs beside [`apply_recoil`].
    mut blocks: Query<
        (&mut Transform, &BreechBlock, &WeaponIndex, &TankRoot),
        Without<RecoilParams>,
    >,
    gates: Query<&WeaponGate>,
) {
    for (mut node, block, slot, root) in &mut blocks {
        let Ok(gate) = gates.get(root.0) else {
            continue;
        };
        let WeaponGateState::Shells(supply) = gate.weapons.get(slot.0).expect(SLOT_IN_GATE) else {
            panic!("{OF_ITS_CYCLE}");
        };
        let stands = block.stands(supply.chambered().is_none());
        if node.translation != stands {
            node.translation = stands;
        }
    }
}

/// The game's damage-model cadence fixture mounts the real deadline and fire consumers.
#[cfg(test)]
pub(crate) fn mount_bot_gate_fixture(app: &mut App) {
    app.add_systems(
        Update,
        (work_weapons, fire).chain().in_set(SimPhase::WeaponFire),
    );
}

#[cfg(test)]
pub(crate) fn spawn_bot_gate_fixture(world: &mut World, cycle: FireCycle) -> Entity {
    let root = tests::spawn_main_gun_rig(world);
    for (mut weapon, tank) in world.query::<(&mut Weapon, &TankRoot)>().iter_mut(world) {
        if tank.0 == root {
            weapon.fire_cycle = cycle.clone();
        }
    }
    world.get_mut::<WeaponGate>(root).unwrap().weapons[0] =
        crate::tank::WeaponGateState::stowed(&cycle, &tests::PLENTY);
    root
}

#[cfg(test)]
mod tests {
    use avian3d::prelude::{Collider, ColliderOf, CollisionLayers, Position, RigidBody, Rotation};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::prelude::*;

    use super::{
        BreechBlock, FireShell, RecoilParams, apply_picks, apply_recoil, fire, plugin,
        tracer_round, work_weapons,
    };
    use crate::command::{RoundSelect, TankCommand};
    use crate::damage::{CrewStation, Crewman, Dead, Group, Part, Requirement, VolumeOf};
    use crate::sim_tick::{SIM_STEP, StepInterval, TickSpan};
    use crate::spec::{FireCycle, RecoilSpec, Trigger};
    use crate::tank::loading::{BeltGate, Racks, ShellSupply};
    use crate::tank::{
        FuzePicks, Muzzle, Tank, TankRoot, TankSim, Weapon, WeaponFuzes, WeaponGate,
        WeaponGateState, WeaponIndex, WeaponRound, WeaponSlots, WeaponState,
    };

    /// The game's damage model: hull recoil is opposite the bore and linear in shot momentum.
    /// The owner requested both the shot-momentum reference and the current response as MEASURED
    /// software readouts; this gate deliberately does not choose their ratio. FIXTURE DATA: the
    /// synthetic mass and speed below exercise the invariant independently of the registry.
    #[test]
    fn hull_recoil_is_an_opposed_linear_response_to_shot_momentum() {
        let (mass, speed) = (3.5, 220.0);
        let impulse = super::recoil_impulse(Dir3::Z, mass, speed);
        assert!(impulse.is_finite() && impulse.z < 0.0);
        assert_eq!(impulse.x, 0.0);
        assert_eq!(impulse.y, 0.0);
        assert_eq!(
            super::recoil_impulse(Dir3::Z, mass * 2.0, speed),
            impulse * 2.0
        );
        assert_eq!(
            super::recoil_impulse(Dir3::Z, mass, speed * 2.0),
            impulse * 2.0
        );
        for (gun, key, round) in crate::guns::GunRegistry::shipped().fired_rounds() {
            let momentum = round.body.mass * round.muzzle_speed;
            let current = -super::recoil_impulse(Dir3::Z, round.body.mass, round.muzzle_speed).z;
            println!(
                "MEASURED software recoil {gun}/{key}: shot_momentum_n_s={momentum:.7} current_n_s={current:.7}"
            );
        }
    }

    /// A loader's seat with its own occupant, as a tank spawns it.
    fn native_loader(root: Entity) -> (CrewStation, Crewman, VolumeOf) {
        (
            CrewStation::Loader,
            Crewman {
                home: CrewStation::Loader,
            },
            VolumeOf(root),
        )
    }

    use std::time::Duration;

    const CYCLIC: TickSpan = TickSpan::duration(Duration::from_millis(100));
    const CHANGE: TickSpan = TickSpan::duration(Duration::from_secs(1));
    const RELOAD: TickSpan = TickSpan::duration(Duration::from_millis(500));
    const MG_CYCLE: FireCycle = FireCycle::Automatic {
        cyclic: StepInterval::steps(CYCLIC.raw() as u16),
        change: CHANGE,
        unit: 2,
        tracer_every: 5,
    };
    /// Fixture: shells of each of the test gun's two kinds, more than any test fires and together
    /// no more than its places hold.
    pub(super) const PLENTY: [u16; 2] = [500; 2];

    fn main_gun_cycle() -> FireCycle {
        FireCycle::Single(Racks::one_group(RELOAD))
    }

    /// The game's damage model: firing carries the collider-exit birth beside the unchanged
    /// visual muzzle. The physics shape and muzzle offset are fixture data.
    #[test]
    fn mounted_fire_keeps_the_muzzle_and_exports_the_source_exit() {
        let mut world = test_world();
        spawn_main_gun_rig(&mut world);
        let muzzle = Vec3::NEG_Z * 5.0;
        world
            .query::<&mut Weapon>()
            .single_mut(&mut world)
            .unwrap()
            .bore_length = 5.0;
        world
            .query_filtered::<&mut Transform, With<Muzzle>>()
            .single_mut(&mut world)
            .unwrap()
            .translation = muzzle;
        let points = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = points.clone();
        world.add_observer(move |fire: On<FireShell>| {
            captured.lock().unwrap().push((fire.origin, fire.birth))
        });
        world.run_system_once(fire).unwrap();
        let points = points.lock().unwrap();
        let &[(visual, birth)] = points.as_slice() else {
            panic!("one mounted round fired")
        };
        assert_eq!(visual, muzzle, "flash and report stay at the muzzle");
        assert!(
            birth.z < -1.0 && birth.z > -1.01,
            "physical birth is the source's forward exit: {birth:?}"
        );
    }

    /// The game's damage model: a fixed bore above its source envelope fires independently of
    /// the body's arbitrary origin. Fixture data puts that origin ahead of the muzzle projection.
    #[test]
    fn a_fixed_weapon_above_the_envelope_fires_with_its_root_ahead_of_its_muzzle() {
        let mut world = test_world();
        spawn_main_gun_rig(&mut world);
        let muzzle = Vec3::new(0.0, 2.0, 1.0);
        world
            .query_filtered::<&mut Transform, With<Muzzle>>()
            .single_mut(&mut world)
            .unwrap()
            .translation = muzzle;
        let points = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = points.clone();
        world.add_observer(move |fire: On<FireShell>| {
            captured.lock().unwrap().push((fire.origin, fire.birth))
        });
        world.run_system_once(fire).unwrap();
        let points = points.lock().unwrap();
        assert_eq!(points.len(), 1, "a clear fixed bore must fire");
        assert_eq!(points[0].0, muzzle);
        assert!(
            points[0].1.z >= muzzle.z,
            "the bore starts behind its muzzle"
        );
    }

    /// A commanded, posed root with `weapon` on its muzzle, stowed with `load`, and a live
    /// Loader. Returns the root and the Loader's volume.
    fn spawn_rig(
        world: &mut World,
        command: TankCommand,
        weapon: Weapon,
        load: &[u16],
    ) -> (Entity, Entity) {
        let (gate, fuzes) = (
            WeaponGateState::stowed(&weapon.fire_cycle, load),
            FuzePicks::of(&weapon.rounds),
        );
        let root = world
            .spawn((
                Tank,
                command,
                Position::default(),
                Rotation::default(),
                TankSim {
                    weapons: vec![WeaponState::default()],
                },
                WeaponGate {
                    weapons: vec![gate],
                    // Fixture: more than any test fires.
                    spare: 1000,
                },
                WeaponFuzes {
                    weapons: vec![fuzes],
                },
                crate::CombatantId(1),
                (RigidBody::Dynamic, Transform::default()),
                Collider::cuboid(2.0, 2.0, 2.0),
                CollisionLayers::new([crate::Layer::Vehicle], avian3d::prelude::LayerMask::ALL),
            ))
            .id();
        // Avian's hierarchy plugin attaches a spawned tank's colliders.
        world.entity_mut(root).insert(ColliderOf { body: root });
        let loader = world.spawn(native_loader(root)).id();
        let muzzle = world
            .spawn((
                Muzzle,
                WeaponIndex(0),
                TankRoot(root),
                Transform::default(),
                ChildOf(root),
                weapon,
            ))
            .id();
        world.entity_mut(root).insert(WeaponSlots(vec![muzzle]));
        (root, loader)
    }

    fn spawn_mg_rig(world: &mut World, load: Requirement) -> (Entity, Entity) {
        let command = TankCommand {
            fire_secondary: true,
            ..default()
        };
        let weapon = Weapon {
            bore_length: 0.4,
            name: "MG".into(),
            rounds: vec![WeaponRound::resolve("7.9mm_AP").expect("a shipped round")],
            fire_cycle: MG_CYCLE,
            recoil: None,
            barrel: None,
            fire: Vec::new(),
            load,
            trigger: Trigger::Secondary,
        };
        spawn_rig(world, command, weapon, &[1])
    }

    pub(super) fn spawn_main_gun_rig(world: &mut World) -> Entity {
        main_gun_rig_of(world, ["88mm_AP", "88mm_APCR"])
    }

    fn main_gun_rig_of(world: &mut World, rounds: [&str; 2]) -> Entity {
        let command = TankCommand {
            fire_primary: true,
            ..default()
        };
        let weapon = Weapon {
            bore_length: 0.4,
            name: "88 mm".into(),
            rounds: rounds
                .map(|key| WeaponRound::resolve(key).expect("a shipped round"))
                .into(),
            fire_cycle: main_gun_cycle(),
            recoil: None,
            barrel: None,
            fire: Vec::new(),
            load: Vec::new(),
            trigger: Trigger::Primary,
        };
        spawn_rig(world, command, weapon, &PLENTY).0
    }

    fn weapon_state(world: &mut World, root: Entity) -> WeaponState {
        world.get::<TankSim>(root).expect("sim on root").weapons[0]
    }

    fn gate_state(world: &World, root: Entity) -> &WeaponGateState {
        &world.get::<WeaponGate>(root).expect("gate on root").weapons[0]
    }

    fn belt(world: &World, root: Entity) -> BeltGate {
        match gate_state(world, root) {
            WeaponGateState::Belt(belt) => *belt,
            WeaponGateState::Shells(_) => panic!("fixture: a belt-fed rig"),
        }
    }

    fn supply(world: &World, root: Entity) -> &ShellSupply {
        match gate_state(world, root) {
            WeaponGateState::Shells(supply) => supply,
            WeaponGateState::Belt(_) => panic!("fixture: a rig loaded by hand"),
        }
    }

    fn test_world() -> World {
        let mut world = World::new();
        world.insert_resource(Time::<Fixed>::from_duration(
            crate::sim_tick::SIM_STEP.timestep,
        ));
        world.insert_resource(crate::WeaponClock(crate::sim_tick::SimTick::new(0)));
        world
    }

    /// The game's damage model: authority firing relies on its spawn-complete composition pose;
    /// losing either pose component is a bug before a shot can be evaluated.
    #[test]
    fn fire_requires_its_compositions_pose() {
        for rotation_gap in [false, true] {
            let mut world = test_world();
            let root = spawn_main_gun_rig(&mut world);
            if rotation_gap {
                world.entity_mut(root).remove::<Rotation>();
            } else {
                world.entity_mut(root).remove::<Position>();
            }
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                world.run_system_once(fire).unwrap();
            }));
            assert!(
                result.is_err(),
                "a missing firing pose is a composition bug"
            );
        }
    }

    /// The game's damage model: every authority tank carries its weapons' state from its spawn on.
    /// One without it must fail before it silently holds fire, even with no trigger held: `fire`
    /// asks for the gate of every weapon on every tick, and the crew's work relies on it.
    #[test]
    fn a_tank_without_its_weapon_state_is_a_bug() {
        let mut world = test_world();
        let root = spawn_main_gun_rig(&mut world);
        *world.get_mut::<TankCommand>(root).unwrap() = TankCommand::default();
        world.entity_mut(root).remove::<(WeaponGate, WeaponFuzes)>();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            world.run_system_once(fire).unwrap();
        }));
        assert!(result.is_err());
    }

    fn pause_test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        crate::state::sim_plugin(&mut app);
        app.insert_state(crate::state::AppState::Playing);
        plugin(&mut app);
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .set_timestep(crate::sim_tick::SIM_STEP.timestep);
        app
    }

    fn set_app_state(app: &mut App, state: crate::state::AppState) {
        app.insert_state(state);
        app.world_mut().run_schedule(StateTransition);
    }

    /// Each fired shell's round, as the shooter source names it, and the muzzle speed it flies at.
    #[derive(Resource, Default)]
    struct FiredRounds(Vec<(u8, f32)>);

    fn record_fired_round(fire: On<crate::ballistics::FireShell>, mut fired: ResMut<FiredRounds>) {
        let source = fire.shooter.expect("a gun's shell names its shooter");
        fired.0.push((source.round, fire.speed));
    }

    /// One fixed tick of the production gun schedule, with this tick's trigger click and round
    /// pick on the rig's command.
    fn gun_tick(app: &mut App, root: Entity, trigger: bool, pick: Option<RoundSelect>) {
        let mut command = app
            .world_mut()
            .get_mut::<TankCommand>(root)
            .expect("command on root");
        command.fire_primary = trigger;
        command.select_round = pick;
        app.world_mut().run_schedule(FixedUpdate);
        app.world_mut().run_schedule(FixedLast);
    }

    fn advance(world: &mut World, ticks: u32) {
        for _ in 0..ticks {
            let mut clock = world.resource_mut::<crate::WeaponClock>();
            clock.0 = clock.0.after(TickSpan::ONE);
            world.run_system_once(work_weapons).unwrap();
        }
    }

    /// Each fired shell's fuze mode and its burst's delay (s).
    #[derive(Resource, Default)]
    struct FiredFuzes(Vec<(u8, Option<f32>)>);

    fn record_fired_fuze(fire: On<crate::ballistics::FireShell>, mut fired: ResMut<FiredFuzes>) {
        fired
            .0
            .push((fire.fuze_mode, fire.burst.map(|burst| burst.delay)));
    }

    /// The game's damage model, on the authority's systems: the fuze toggle steps the mode of the
    /// round the next load takes and no other, a one-mode round has nothing to toggle, and the shot
    /// fires the round in the gun in the mode picked for it, with that mode's delay in its burst.
    #[test]
    fn the_fuze_toggle_picks_the_mode_a_shot_fires_with() {
        let mut world = test_world();
        world.init_resource::<FiredFuzes>();
        world.add_observer(record_fired_fuze);
        // Fixture: a round with two fuze modes first, one with a single mode second.
        let keys = ["88mm_HE", "88mm_APHE_ring"];
        let rounds = keys.map(|key| WeaponRound::resolve(key).unwrap());
        assert_eq!(rounds[1].fuze_modes().len(), 1, "fixture: a one-mode fuze");
        let root = main_gun_rig_of(&mut world, keys);
        let default = rounds[0].round.fuze_mode;
        let picked = (default + 1) % u8::try_from(rounds[0].fuze_modes().len()).unwrap();
        let delay = rounds[0].fuze_modes()[usize::from(picked)].delay_s;
        let toggled = |world: &mut World, next: u8| {
            let mut command = world.get_mut::<TankCommand>(root).unwrap();
            command.select_round = Some(RoundSelect {
                weapon: 0,
                round: next,
            });
            command.toggle_fuze = Some(0);
            world.run_system_once(apply_picks).unwrap();
            let picks = &world.get::<WeaponFuzes>(root).unwrap().weapons[0];
            [0, 1].map(|index| picks.mode(index))
        };
        let one_mode = rounds[1].round.fuze_mode;
        assert_eq!(toggled(&mut world, 0), [picked, one_mode]);
        assert_eq!(toggled(&mut world, 1), [picked, one_mode]);
        assert_eq!(supply(&world, root).next(), 1, "the next load is another's");

        world.run_system_once(fire).unwrap();
        assert_eq!(
            world.resource::<FiredFuzes>().0,
            [(picked, Some(delay))],
            "the shot carries its own round's mode and delay"
        );
    }

    /// The belt lifecycle, on the real systems: firing walks the belt down no faster than the
    /// mechanism cycles, a dry belt blocks fire and starts its change by itself, and the changed
    /// belt is full and fires.
    #[test]
    fn a_belt_runs_dry_is_changed_and_fires_again() {
        let mut world = test_world();
        // Ungated change (`load: []`) — the crew gate has its own test below.
        let (root, _) = spawn_mg_rig(&mut world, Vec::new());
        let mut shots = Vec::new();
        let dry = CYCLIC.raw();
        // The change begins with the next tick's work.
        let changed = dry + 1 + CHANGE.raw();
        for _ in 0..=changed + CYCLIC.raw() {
            world.run_system_once(fire).unwrap();
            let fired = weapon_state(&mut world, root).rounds_fired;
            if fired as usize > shots.len() {
                shots.push(world.resource::<crate::WeaponClock>().0.raw());
            }
            advance(&mut world, 1);
        }
        assert_eq!(
            shots,
            [0, dry, changed, changed + CYCLIC.raw()],
            "two rounds, the change, and the next belt's two"
        );
    }

    /// The moments (s) an ungated belt of the gun's leaves rounds at in a minute on the authority's
    /// systems, the trigger held at every step but those `released` names.
    fn moments(interval: StepInterval, released: core::ops::Range<u32>) -> Vec<f64> {
        #[derive(Resource, Default)]
        struct Moments(Vec<f64>);
        let mut world = test_world();
        world.insert_resource(crate::ShotClock(crate::sim_tick::SimTick::new(0)));
        world.init_resource::<Moments>();
        world.add_observer(
            |fire: On<crate::ballistics::FireShell>, mut moments: ResMut<Moments>| {
                let step = fire.shot.expect("a clock runs").fire_tick;
                let steps = f64::from(step) + fire.into_step.fraction();
                moments.0.push(steps * SIM_STEP.dt_f64());
            },
        );
        let (root, _) = spawn_mg_rig(&mut world, Vec::new());
        let muzzle = world.get::<WeaponSlots>(root).unwrap().0[0];
        world.get_mut::<Weapon>(muzzle).unwrap().fire_cycle = FireCycle::Automatic {
            cyclic: interval,
            change: CHANGE,
            unit: u32::MAX,
            tracer_every: 0,
        };
        world.get_mut::<WeaponGate>(root).unwrap().weapons[0] = WeaponGateState::belt_of(u32::MAX);
        for step in 0..crate::sim_tick::seconds(60) {
            world.get_mut::<TankCommand>(root).unwrap().fire_secondary = !released.contains(&step);
            world.run_system_once(fire).unwrap();
            advance(&mut world, 1);
            let now = world.resource::<crate::WeaponClock>().0;
            world.insert_resource(crate::ShotClock(now));
        }
        core::mem::take(&mut world.resource_mut::<Moments>().0)
    }

    /// A gun fires at its sheet's rate whatever the step: a player tells two guns apart by it, and
    /// hears an even burst. Mutants: the time to the next round rounded up to steps, its remainder
    /// dropped, the round's moment left out of the shot.
    #[test]
    fn a_long_burst_is_even_and_at_the_sheets_rate() {
        // Fixture: three rates, none a whole number of steps apart.
        for rpm in [700, 900, 1100_u32] {
            let interval = StepInterval::from_secs(60.0 / f64::from(rpm)).unwrap();
            let moments = moments(interval, 0..0);
            let rounds = u32::try_from(moments.len()).unwrap();
            assert!(rounds.abs_diff(rpm) <= 1, "{rpm} a minute: {rounds}");
            for pair in moments.windows(2) {
                let apart = pair[1] - pair[0];
                let due = interval.duration().as_secs_f64();
                assert!((apart - due).abs() < 1e-6, "{rpm} a minute: {apart} s");
            }
        }
    }

    /// Letting go of the trigger owes the gun nothing: the burst after a pause starts with the step
    /// that presses it, at the gun's own rate. A mutant that counts on from the last round fires the
    /// pause's rounds at once, or starts late.
    #[test]
    fn a_pause_owes_no_rounds() {
        // Fixture: a pause of 32 steps, the interval two and a half.
        let interval = StepInterval::from_secs(2.5 * SIM_STEP.dt_f64()).unwrap();
        let steps: Vec<f64> = (moments(interval, 12..44).iter())
            .map(|moment| moment / SIM_STEP.dt_f64())
            .take(8)
            .collect();
        assert_eq!(steps, [0.0, 2.5, 5.0, 7.5, 10.0, 44.0, 46.5, 49.0]);
    }

    /// A moving tank's flash and tracer stay on its gun: each round leaves from where the hull has
    /// carried the muzzle by its moment. Mutants: the step's own pose for the muzzle, for the birth
    /// or for both.
    #[test]
    fn a_moving_gun_fires_from_where_its_muzzle_is_by_then() {
        #[derive(Resource, Default)]
        struct Left(Vec<(f64, Vec3, Vec3)>);
        let mut world = test_world();
        world.init_resource::<Left>();
        world.add_observer(|fire: On<FireShell>, mut left: ResMut<Left>| {
            let into = fire.into_step.fraction();
            left.0.push((into, fire.origin, fire.birth));
        });
        let (root, _) = spawn_mg_rig(&mut world, Vec::new());
        let muzzle = world.get::<WeaponSlots>(root).unwrap().0[0];
        // Fixture: an interval of two and a half steps, a turning hull that no recoil moves.
        world.get_mut::<Weapon>(muzzle).unwrap().fire_cycle = FireCycle::Automatic {
            cyclic: StepInterval::from_secs(2.5 * SIM_STEP.dt_f64()).unwrap(),
            change: CHANGE,
            unit: 2,
            tracer_every: 0,
        };
        let at = Vec3::new(0.0, 2.0, -3.0);
        world.get_mut::<Transform>(muzzle).unwrap().translation = at;
        let (speed, turn) = (Vec3::new(9.0, 1.0, -12.0), Vec3::Y);
        world.entity_mut(root).insert((
            avian3d::prelude::RigidBody::Dynamic,
            avian3d::prelude::LinearVelocity(speed),
            avian3d::prelude::AngularVelocity(turn),
            avian3d::dynamics::integrator::VelocityIntegrationData::default(),
        ));
        for _ in 0..=3 {
            world.run_system_once(fire).unwrap();
            advance(&mut world, 1);
        }
        let left = &world.resource::<Left>().0;
        let [(0.0, first, born), (0.5, second, reborn)] = left[..] else {
            panic!("a round on the step and one half a step in: {left:?}")
        };
        assert_eq!(first, at);
        let carried = (speed + turn.cross(at)) * 0.5 * SIM_STEP.dt();
        assert!((second - first).distance(carried) < 1e-5, "{second}");
        assert!((reborn - born).distance(carried) < 1e-5, "{reborn}");
    }

    /// The game's damage model: the mechanism's interval runs out with the crew out of action, but
    /// a dry belt waits for them, its state unchanged however long that takes, so nothing is sent.
    #[test]
    fn a_belt_change_is_crew_gated_and_the_cyclic_interval_is_not() {
        let mut world = test_world();
        let (root, loader) = spawn_mg_rig(&mut world, vec![Group::Single(Part::Loader)]);
        world.entity_mut(loader).insert(Dead);

        world.run_system_once(fire).unwrap();
        advance(&mut world, CYCLIC.raw());
        world.run_system_once(fire).unwrap();
        assert_eq!(belt(&world, root).rounds, 0, "the second round fired");
        let waiting = belt(&world, root);
        advance(&mut world, 255);
        assert_eq!(belt(&world, root), waiting);

        world.entity_mut(loader).remove::<Dead>();
        // The first tick with somebody there starts the change, then its whole span runs.
        advance(&mut world, CHANGE.raw());
        assert_eq!(belt(&world, root).rounds, 0);
        advance(&mut world, 1);
        assert_eq!(belt(&world, root).rounds, 2);
    }

    /// The game's damage model: a load goes on at the rate of the weapon's own `load` requirement,
    /// the one the evaluator resolves, for shells and belts alike. A mutant that reads the `fire`
    /// requirement, or treats a foreign loader as a switch, ends on another tick.
    #[test]
    fn a_backfilled_loader_works_at_their_competence() {
        let rate = crate::damage::competence(CrewStation::Driver, CrewStation::Loader);
        let taking = |span: TickSpan| (f64::from(span.raw()) / f64::from(rate)).ceil() as u32;
        let gated = vec![Group::Single(Part::Loader)];

        let mut world = test_world();
        let root = spawn_main_gun_rig(&mut world);
        let loader = world
            .query_filtered::<Entity, With<CrewStation>>()
            .single(&world)
            .unwrap();
        let foreign = Crewman {
            home: CrewStation::Driver,
        };
        world.entity_mut(loader).insert(foreign);
        world
            .query_filtered::<&mut Weapon, With<Muzzle>>()
            .single_mut(&mut world)
            .unwrap()
            .load = gated.clone();
        world.run_system_once(fire).unwrap();
        advance(&mut world, taking(RELOAD) - 1);
        assert_eq!(supply(&world, root).chambered(), None);
        advance(&mut world, 1);
        assert_eq!(supply(&world, root).chambered(), Some(0));

        let mut world = test_world();
        let (root, loader) = spawn_mg_rig(&mut world, gated);
        world.entity_mut(loader).insert(foreign);
        world.run_system_once(fire).unwrap();
        advance(&mut world, CYCLIC.raw());
        world.run_system_once(fire).unwrap();
        // The change begins with the first tick's work.
        advance(&mut world, taking(CHANGE));
        assert_eq!(belt(&world, root).rounds, 0);
        advance(&mut world, 1);
        assert_eq!(belt(&world, root).rounds, 2);
    }

    /// An offline pause freezes a load: neither the clock nor the gate moves through it, and the
    /// load ends as many ticks after the pause as were left before it.
    #[test]
    fn an_offline_pause_freezes_a_load() {
        let mut app = pause_test_app();
        let root = spawn_main_gun_rig(app.world_mut());
        gun_tick(&mut app, root, true, None);
        let loading = supply(app.world(), root).clone();
        set_app_state(&mut app, crate::state::AppState::Paused);
        for _ in 0..2 * RELOAD.raw() {
            gun_tick(&mut app, root, true, None);
        }
        assert_eq!(*supply(app.world(), root), loading);
        set_app_state(&mut app, crate::state::AppState::Playing);
        for _ in 1..RELOAD.raw() {
            gun_tick(&mut app, root, true, None);
        }
        assert_eq!(weapon_state(app.world_mut(), root).rounds_fired, 1);
        gun_tick(&mut app, root, true, None);
        assert_eq!(weapon_state(app.world_mut(), root).rounds_fired, 2);
    }

    /// The belt cadence is exact: `tracer_every == 1` traces every round; `5` traces exactly rounds
    /// 0, 5, 10, … (one-in-five, counting the belt from the first round); `0` is a tracerless belt
    /// that never traces. The authority publishes this fact for client presentation.
    #[test]
    fn tracer_cadence_is_every_nth() {
        // 1 = always.
        for n in 0..20u32 {
            assert!(
                tracer_round(n, 1),
                "tracer_every=1 traces every round (round {n})"
            );
        }
        // 5 = one-in-five, phased on the belt start.
        for n in 0..20u32 {
            assert_eq!(
                tracer_round(n, 5),
                n % 5 == 0,
                "tracer_every=5 traces rounds 0,5,10,… (round {n})"
            );
        }
        assert!(tracer_round(0, 5), "the first round of a belt traces");
        assert!(!tracer_round(1, 5));
        assert!(!tracer_round(4, 5));
        assert!(tracer_round(5, 5));
        // 0 = never (a future stealth belt).
        for n in 0..20u32 {
            assert!(
                !tracer_round(n, 0),
                "tracer_every=0 never traces (round {n})"
            );
        }
    }

    /// A network composition publishes the current fixed tick before `GameplaySet`, so a local
    /// firing event is born with the identity the server puts on its matching `FireEvent`. This is
    /// the event seam: downstream observers must never see an attributed local round as unkeyed.
    #[test]
    fn locally_fired_shell_event_already_carries_its_shot_id() {
        use crate::ballistics::FireShell;

        #[derive(Resource, Default)]
        struct FiredShot(Option<crate::ShotId>);

        fn capture(fire: On<FireShell>, mut fired: ResMut<FiredShot>) {
            fired.0 = fire.shot;
        }

        let mut world = test_world();
        world.insert_resource(crate::ShotClock(crate::sim_tick::SimTick::new(81)));
        world.init_resource::<FiredShot>();
        world.add_observer(capture);
        let (_root, _) = spawn_mg_rig(&mut world, Vec::new());

        world.run_system_once(fire).unwrap();

        assert_eq!(
            world.resource::<FiredShot>().0,
            Some(crate::ShotId {
                combatant: crate::CombatantId(1),
                weapon: 0,
                fire_tick: 81,
            }),
            "a locally fired network shell is keyed at the FireShell seam",
        );
    }

    #[test]
    #[should_panic(expected = "network tank fired without spawn-complete CombatantId")]
    fn network_fire_rejects_a_root_missing_its_spawn_identity() {
        let mut world = test_world();
        world.insert_resource(crate::ShotClock(crate::sim_tick::SimTick::new(81)));
        let (root, _) = spawn_mg_rig(&mut world, Vec::new());
        world.entity_mut(root).remove::<crate::CombatantId>();

        world.run_system_once(fire).unwrap();
    }

    /// The game's damage model: a replica's device cannot spend rounds, move the weapon state the
    /// server sends, or author a shot bundle.
    /// Mount the shipped gun plugin so deleting its authority gate fails this proof.
    #[test]
    fn a_replica_never_fires_from_local_device_commands() {
        #[derive(Resource, Default)]
        struct Fired(usize);
        let mut app = pause_test_app();
        app.insert_resource(crate::ClientReplica)
            .init_resource::<Fired>();
        app.add_observer(
            |_: On<crate::ballistics::FireShell>, mut fired: ResMut<Fired>| fired.0 += 1,
        );
        let root = spawn_main_gun_rig(app.world_mut());
        let sent = gate_state(app.world(), root).clone();
        gun_tick(&mut app, root, true, Some(APCR));
        assert_eq!(app.world().resource::<Fired>().0, 0);
        assert_eq!(weapon_state(app.world_mut(), root).rounds_fired, 0);
        assert_eq!(*gate_state(app.world(), root), sent);
    }

    /// A client shows every load at the clock its server's ticks publish: the local fallback must
    /// not put it one tick ahead between two of them. Fixture: both clocks at tick 42.
    #[test]
    fn a_published_weapon_clock_never_advances_between_network_ticks() {
        let mut app = pause_test_app();
        let published = crate::sim_tick::SimTick::new(42);
        app.insert_resource(crate::PublishedWeaponClock)
            .insert_resource(crate::WeaponClock(published));
        app.world_mut().run_schedule(FixedLast);
        assert_eq!(app.world().resource::<crate::WeaponClock>().0, published);
    }

    /// Fixture: a pick of the test gun's second round.
    const APCR: RoundSelect = RoundSelect {
        weapon: 0,
        round: 1,
    };

    /// On the production gun schedule as the authority: a shot fires the round in the gun, the
    /// first pick of another only marks the next load, and the load the shot begins takes it. Every
    /// replica binds the fired round by the index this yields.
    #[test]
    fn a_pick_is_loaded_after_the_shot_and_the_shot_fires_what_is_in_the_gun() {
        let mut app = pause_test_app();
        app.init_resource::<FiredRounds>();
        app.add_observer(record_fired_round);
        let root = spawn_main_gun_rig(app.world_mut());
        // Fixture data: the rig's two rounds, told apart by muzzle speed.
        let speeds = ["88mm_AP", "88mm_APCR"].map(|key| {
            WeaponRound::resolve(key)
                .expect("a shipped round")
                .round
                .muzzle_speed
        });
        assert_ne!(speeds[0], speeds[1], "the fixture's rounds must differ");

        gun_tick(&mut app, root, false, Some(APCR));
        // This second pick would take the shell out of the gun, but its tick's shot comes first.
        gun_tick(&mut app, root, true, Some(APCR));
        for _ in 0..3 * RELOAD.raw() {
            gun_tick(&mut app, root, false, None);
        }
        gun_tick(&mut app, root, true, None);
        assert_eq!(
            app.world().resource::<FiredRounds>().0,
            [(0, speeds[0]), (1, speeds[1])]
        );
    }

    /// Outside input: a pick or a toggle that names no weapon or round of the tank changes
    /// nothing, and the server goes on.
    #[test]
    fn a_pick_of_nothing_the_tank_has_is_refused() {
        let mut world = test_world();
        let root = spawn_main_gun_rig(&mut world);
        let state = |world: &World| {
            let root = world.entity(root);
            (
                root.get::<WeaponGate>().cloned(),
                root.get::<WeaponFuzes>().cloned(),
            )
        };
        let before = state(&world);
        for (weapon, round) in [(0, 2), (0, u8::MAX), (1, 0)] {
            let mut command = world.get_mut::<TankCommand>(root).unwrap();
            command.select_round = Some(RoundSelect { weapon, round });
            command.toggle_fuze = Some(u8::MAX);
            world.run_system_once(apply_picks).unwrap();
        }
        assert_eq!(state(&world), before);
    }

    /// The breech block stands shut while a shell lies in the gun and open from the tick the shot
    /// leaves until the next shell is in: what a round then meets is the block where it stands.
    /// Driven through the app's own schedule, so that a block moved before the shot of its tick, or
    /// left out of the schedule, fails too. Fixture: a block that falls 0.2 m.
    #[test]
    fn the_breech_block_stands_open_until_the_next_shell_is_in() {
        let mut app = pause_test_app();
        let root = spawn_main_gun_rig(app.world_mut());
        let block = BreechBlock {
            shut: Vec3::new(0.0, 1.0, 2.0),
            open: Vec3::new(0.0, 0.8, 2.0),
        };
        let node = (app.world_mut())
            .spawn((
                block,
                Transform::from_translation(block.shut),
                WeaponIndex(0),
                TankRoot(root),
            ))
            .id();
        let mut seen = Vec::new();
        for tick in 0..2000 {
            gun_tick(&mut app, root, tick == 1, None);
            let world = app.world();
            let is_empty = supply(world, root).chambered().is_none();
            let at = world.get::<Transform>(node).expect("the block's node");
            assert_eq!(at.translation, block.stands(is_empty), "tick {tick}");
            assert_eq!(block.is_open(at), is_empty, "tick {tick}");
            if seen.last() != Some(&is_empty) {
                seen.push(is_empty);
            }
        }
        assert_eq!(seen, [false, true, false], "shot, loaded again");
    }

    /// Invariant: a recoiling barrel never travels past its recoil stop, however fast it is kicked,
    /// and stops dead there: `RecoilSpec::stepped` holds the offset at `max_length` and zeroes the
    /// velocity.
    /// A kick every tick, the fastest any weapon fires (`arm` spaces shots at least
    /// a tick apart), drives the spring past the stop; a mutant that drops the clamp carries the
    /// barrel through it, and one that keeps the velocity at the stop leaves it moving there.
    #[test]
    fn rapid_kicks_never_carry_the_barrel_past_its_recoil_stop() {
        // Fixture data: a stiff kick against a short stop, at the simulation owner's tick.
        const KICK: f32 = 2.0;
        const STOP: f32 = 0.3;
        let rest = Vec3::new(0.0, 1.0, 2.0);
        let mut world = World::new();
        let mut time = Time::<()>::default();
        time.advance_by(crate::sim_tick::SIM_STEP.timestep);
        world.insert_resource(time);
        let root = world
            .spawn(TankSim {
                weapons: vec![WeaponState::default()],
            })
            .id();
        let barrel = world
            .spawn((
                Transform::from_translation(rest),
                RecoilParams {
                    rest,
                    spring: RecoilSpec::of(KICK, 90.0, 14.0, STOP),
                },
                WeaponIndex(0),
                TankRoot(root),
            ))
            .id();

        let mut at_stop = 0;
        for tick in 0..256 {
            world.get_mut::<TankSim>(root).expect("sim on root").weapons[0].recoil_velocity += KICK;
            world.run_system_once(apply_recoil).unwrap();
            let state = weapon_state(&mut world, root);
            assert!(
                (0.0..=STOP).contains(&state.recoil_offset),
                "tick {tick}: offset {} outside [battery, stop {STOP}]",
                state.recoil_offset
            );
            assert_eq!(
                world.get::<Transform>(barrel).expect("barrel").translation,
                rest + Vec3::Z * state.recoil_offset,
                "tick {tick}: the barrel node sits where the offset says",
            );
            if state.recoil_offset == STOP {
                at_stop += 1;
                assert_eq!(
                    state.recoil_velocity, 0.0,
                    "tick {tick}: the barrel stops dead at the stop"
                );
            }
        }
        assert!(at_stop > 0, "a kick every tick reaches the stop");
    }
}
