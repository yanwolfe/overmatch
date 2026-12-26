use avian3d::prelude::{
    AngularInertia, CenterOfMass, ComputedAngularInertia, ComputedCenterOfMass, ComputedMass, Mass,
    NoAutoAngularInertia, NoAutoCenterOfMass, NoAutoMass,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::gunner::GunnerView;
use super::loading::ForeignGate;
use super::servo::ServoState;
use crate::command::TankCommand;
use crate::damage::Requirement;
use crate::spec::{FireCycle, RecoilSpec, Trigger};
use crate::track::sim::{TrackContacts, TrackDrive, TrackGrip};

/// The game's damage model: explicit and solver mass properties change in the same transaction.
/// Avian repeats these copies in Prepare. Publish them at spawn and detachment so the next
/// tick's track drive, which reads Computed* before Prepare, sees the current body.
pub(crate) fn explicit_mass(mass: f32, centre: Vec3, inertia: AngularInertia) -> impl Bundle {
    (
        Mass(mass),
        CenterOfMass(centre),
        inertia,
        ComputedMass::new(mass),
        ComputedCenterOfMass(centre),
        ComputedAngularInertia::from(inertia),
        NoAutoMass,
        NoAutoCenterOfMass,
        NoAutoAngularInertia,
    )
}

#[derive(Component)]
pub struct Turret;

/// The turret's rigid-body data, built with its tank kind's template from the sheet's `turret`
/// block and the tank's geometry, so the launch reads it from the entity rather than from the
/// asset. The template derives the fixed hull body from this assembly at rest before spawning.
#[derive(Component, Clone, Copy)]
pub struct TurretBody {
    /// Mass (kg).
    pub mass: f32,
    /// The sheet's turret box ([`crate::spec::TurretSpec::angular_inertia`]).
    pub angular_inertia: avian3d::prelude::AngularInertia,
    /// The assembly's mass centre in its node's frame (m), a StandIn for its substances' densities:
    /// the centroid of its hard volumes at rest, every volume one density and an overlap counted
    /// twice ([`crate::ballistics::armour_set::ArmourTemplate::mass_centre`]). The sheet states no
    /// centre and `materials.ron` no density for most of its substances; per-substance densities,
    /// or an authored centre node as the hull has, replace it.
    pub centre_of_mass: Vec3,
}

/// The game's damage model: the hull's fixed rigid body, admitted at template build and carried
/// on the root from spawn. Private fields keep every instance behind the rest-pose load gate.
#[derive(Component, Clone, Copy)]
pub(crate) struct HullBody {
    mass: f32,
    centre: Vec3,
    inertia: AngularInertia,
}

impl HullBody {
    /// Subtract the assembly at its authored rest pose from the full vehicle. The sheet gate
    /// admits finite positive full-vehicle moments and mass greater than assembly mass.
    pub(crate) fn new(
        file: &str,
        mass: f32,
        centre: Vec3,
        inertia: AngularInertia,
        assembly: TurretBody,
        rest: Transform,
    ) -> Self {
        let remainder = mass - assembly.mass;
        let assembly_centre = rest.transform_point(assembly.centre_of_mass);
        let hull_centre = (mass * centre - assembly.mass * assembly_centre) / remainder;
        // Parallel-axis theorem about the vehicle centre, then the hull's own centre:
        // I_full = I_h + m_h PA(c_h-c_full) + R I_a Rᵀ + m_a PA(c_a-c_full).
        let tensor = inertia.tensor().to_mat3()
            - assembly
                .angular_inertia
                .tensor()
                .rotated(rest.rotation)
                .shifted(assembly.mass, assembly_centre - centre)
                .to_mat3()
            - AngularInertia::ZERO
                .tensor()
                .shifted(remainder, hull_centre - centre)
                .to_mat3();
        let fix = format!(
            "{file}: mass/inertia_extents full-vehicle box and model Center_Of_Mass versus \
             turret.mass/inertia_extents and assembly rest position (turret.node and model frames): \
             rest-pose hull remainder must be finite and positive-definite. Reconcile the \
             full-vehicle box with the assembly's mass, inertia and rest position"
        );
        assert!(
            remainder.is_finite()
                && remainder > 0.0
                && hull_centre.is_finite()
                && tensor.is_finite(),
            "{fix}"
        );
        // Sylvester's criterion on the raw symmetric remainder, before Avian's eigensolver can
        // approximate small off-diagonal terms away. f64 products cover the f32 tensor's range
        // without an absolute cutoff that would change admission with the body's scale.
        let raw = tensor.as_dmat3();
        assert!(
            raw.x_axis.x > 0.0
                && raw.x_axis.x * raw.y_axis.y - raw.x_axis.y * raw.x_axis.y > 0.0
                && raw.determinant() > 0.0,
            "{fix}"
        );
        let inertia = AngularInertia::from_mat3_unchecked(tensor);
        let margin = inertia.principal.min_element();
        assert!(
            inertia.principal.is_finite() && margin > 0.0,
            "{fix}; smallest rest-pose moment {margin} kg m²"
        );
        debug!("{file}: DERIVED rest-pose hull inertia margin {margin} kg m²");
        Self {
            mass: remainder,
            centre: hull_centre,
            inertia,
        }
    }

    pub(crate) fn properties(self) -> (f32, Vec3, AngularInertia) {
        (self.mass, self.centre, self.inertia)
    }
}

#[derive(Component)]
pub struct Gun;

#[derive(Component)]
pub struct Hull;

/// Local simulation root. Command and drive state are required in the same construction flush.
#[derive(Component)]
#[require(TankCommand, TrackDrive, TrackGrip, TrackContacts)]
pub struct Tank;

/// Selects the tank that local input and player-facing systems address.
#[derive(Component)]
pub struct Controlled;

/// No controlled tank is a legitimate state before spawn and between possessions. Multiple
/// matches violate local input ownership and must never read as that absence.
pub(crate) fn controlled_one<T>(
    result: Result<T, bevy::ecs::query::QuerySingleError>,
) -> Option<T> {
    match result {
        Ok(one) => Some(one),
        Err(bevy::ecs::query::QuerySingleError::NoEntities(_)) => None,
        Err(bevy::ecs::query::QuerySingleError::MultipleEntities(_)) => {
            panic!("a player controls at most one tank; multiple Controlled entities matched")
        }
    }
}

/// Required rig handles, resolved and validated during complete construction.
#[derive(Component)]
pub struct Rig {
    pub hull: Entity,
    /// Detachable structural assembly. It need not itself be a servo.
    pub turret: Entity,
    /// The Gunner's yaw servo, resolved from the sheet independently of the structural assembly.
    /// Sight margins and the public aim-angle stream address this servo.
    pub gunner_yaw: Entity,
    pub gun: Entity,
    pub muzzle: Entity,
}

/// A crewman's viewpoint a player can take.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewKind {
    Gunner,
    Commander,
}

impl ViewKind {
    pub fn label(self) -> &'static str {
        match self {
            ViewKind::Gunner => "Gunner sight",
            ViewKind::Commander => "Commander view",
        }
    }
}

/// The Commander's view on the orbit camera.
#[derive(Clone)]
pub struct CommanderView {
    /// Vertical field of view (radians).
    pub fov: f32,
    /// Where the turret was built on the tank (m, in the root's frame), which the camera turns about.
    /// It holds for a launched turret too, which hangs on the tank no more.
    pub pivot: Vec3,
    pub requires: Requirement,
}

/// Both player views, complete at spawn.
#[derive(Component, Clone)]
pub struct TankViews {
    pub gunner: GunnerView,
    pub commander: CommanderView,
}

impl TankViews {
    /// The gate that decides whether the view is open.
    pub fn requires(&self, kind: ViewKind) -> &Requirement {
        match kind {
            ViewKind::Gunner => &self.gunner.requires,
            ViewKind::Commander => &self.commander.requires,
        }
    }
}

#[derive(Component)]
pub struct Muzzle;

/// The recoiling barrel node (child of `Gun`, parent of `Muzzle`).
#[derive(Component)]
pub struct GunBarrel;

/// Runtime weapon configuration attached to its muzzle.
#[derive(Component, Clone)]
pub struct Weapon {
    /// Logical authored name, distinct from the muzzle node name.
    pub name: String,
    /// The game's damage model: validated distance from the muzzle back to the bore start (m).
    pub bore_length: f32,
    /// Every round the weapon can load, in authored order. A gate's kinds
    /// ([`super::loading::ShellSupply`]) and a fired round's `ShotSource::round` index this list.
    pub rounds: Vec<WeaponRound>,
    /// The mount's places for shells or its belt joined with its gun's mechanism, and with them
    /// the edge-versus-level input semantics.
    pub fire_cycle: FireCycle,
    pub recoil: Option<RecoilSpec>,
    pub barrel: Option<Entity>,
    /// Damage/crew gates for firing and loading.
    pub fire: Requirement,
    pub load: Requirement,
    /// Command channel for this weapon; independent of its mechanism.
    pub trigger: Trigger,
    /// The gun's report clips (asset-relative paths); empty = a silent weapon. `sfx` rolls one per
    /// round off this list.
    pub report_clips: Vec<String>,
}

/// One round a weapon can load, resolved at spawn: its name from the round registry
/// (`assets/rounds/`), the round itself fired from the gun that chambers it (`assets/guns/`).
#[derive(Clone, Debug, PartialEq)]
pub struct WeaponRound {
    /// The registry key: the data's handle, never shown to a player.
    pub key: String,
    /// The registry's display name, drawn whole by the shipped font.
    pub name: String,
    /// The body the force law binds, the muzzle speed and the wound rate, its burst set to the
    /// fuze's default mode.
    pub(crate) round: crate::rounds::Round,
    /// The round's fuze as authored, whose modes the crew picks among; `None` for an inert round.
    pub(crate) fuze: Option<crate::rounds::fuze::Spec>,
}

impl WeaponRound {
    /// The round as fired in fuze mode `index`: its burst carries that mode's delay. `None` for an
    /// index its fuze does not list, and for any index but 0 on an inert round: the server's and
    /// the receiver's bound check on a mode index, never a fallback to the default.
    pub(crate) fn in_mode(&self, index: u8) -> Option<crate::rounds::Round> {
        let mut round = self.round;
        match (&self.fuze, round.burst.as_mut()) {
            (Some(fuze), Some(burst)) => burst.delay = fuze.delay_s(index)?,
            (None, None) if index == 0 => {}
            _ => return None,
        }
        round.fuze_mode = index;
        Some(round)
    }

    /// The modes the crew can pick among: the fuze's list, empty for an inert round.
    pub(crate) fn fuze_modes(&self) -> &[crate::rounds::fuze::Mode] {
        self.fuze.as_ref().map_or(&[], |fuze| &fuze.modes)
    }

    /// The shipped round keyed `key`, fired from the shipped gun `gun`, or the error naming either.
    pub(crate) fn fired_from(gun: &str, key: &str) -> Result<Self, crate::guns::GunError> {
        Self::named(key, |guns| guns.round(gun, key))
    }

    /// The shipped round keyed `key`, fired from the one shipped gun that chambers it, or the
    /// error naming it: the handle the tests and the dev capture's shot cue fire by.
    pub(crate) fn resolve(key: &str) -> Result<Self, crate::guns::GunError> {
        Self::named(key, |guns| guns.round_by_key(key))
    }

    /// The round keyed `key`, named and fuzed by the round registry, fired as `round` gives it.
    fn named(
        key: &str,
        round: impl FnOnce(
            &crate::guns::GunRegistry,
        ) -> Result<crate::rounds::Round, crate::guns::GunError>,
    ) -> Result<Self, crate::guns::GunError> {
        let registry = crate::rounds::RoundRegistry::shipped();
        let name = registry.name(key).map_err(crate::guns::GunError::Round)?;
        let fuze = registry
            .get(key)
            .map_err(crate::guns::GunError::Round)?
            .fuze;
        Ok(Self {
            key: key.to_owned(),
            name: name.to_owned(),
            round: round(crate::guns::GunRegistry::shipped())?,
            fuze,
        })
    }
}

impl Weapon {
    /// The weapon `name` as `spec` authors it: every stowed round fired from the mount's gun, the
    /// mount's fire mode joined with the gun's mechanism, the gun's report, its recoiling barrel
    /// `barrel`. An error names what does not resolve; on a validated spec this is `Ok`.
    pub(crate) fn of_spec(
        name: &str,
        spec: &crate::spec::WeaponSpec,
        barrel: Option<Entity>,
    ) -> Result<Self, String> {
        let rounds = spec
            .stowage
            .iter()
            .map(|stowed| WeaponRound::fired_from(&spec.gun, &stowed.round))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|err| err.to_string())?;
        let report_clips = crate::guns::GunRegistry::shipped()
            .gun(&spec.gun)
            .map_err(|err| err.to_string())?
            .report_clips()
            .to_vec();
        Ok(Self {
            name: name.to_owned(),
            bore_length: spec.bore_length.0,
            rounds,
            fire_cycle: spec.fire_cycle.clone(),
            recoil: spec.recoil.clone(),
            barrel,
            fire: spec.fire.clone(),
            load: spec.load.clone(),
            trigger: spec.trigger,
            report_clips,
        })
    }
}

/// The tank's engine recording and the facts its playback speed is derived from — spec data on the
/// root, carried by every tank with an authored `engine.sound` (local, headless, and replicated
/// alike). Its absence is silence. The rpm→playback-speed law lives in `sfx`.
#[derive(Component, Clone)]
pub struct EngineSound {
    /// Asset-relative path to the seamless loop.
    pub clip: String,
    /// Cylinder pops per second in the recording at playback speed 1.0 (MEASURED).
    pub clip_pop_hz: f32,
    /// Cylinders in the engine — with the four-stroke cycle, the crank's firing rate.
    pub cylinders: u32,
    /// The crank band the recording is mapped across.
    pub idle_rpm: f32,
    pub governed_rpm: f32,
}

/// Which track a roadwheel drives (for differential thrust). Left wheels sit at −X, right at +X.
/// `Deserialize` because each station's side is AUTHORED in `<tank>.tank.ron` now
/// ([`crate::spec::RoadwheelSpec`]) rather than parsed out of the node name.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
pub enum TrackSide {
    Left,
    Right,
}

/// Load-bearing belt-contact station; sprockets and idlers are excluded.
#[derive(Component)]
pub struct Roadwheel {
    pub side: TrackSide,
}

/// Direct owner link for rig-part systems that need root state.
#[derive(Component)]
pub struct TankRoot(pub Entity);

/// Local per-weapon rollback state that does not decide whether a round may fire. The authoritative
/// fire gate lives in the separately replicated [`super::loading::WeaponGate`] component.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct WeaponState {
    pub recoil_offset: f32,
    pub recoil_velocity: f32,
    /// Belt phase used to derive tracer cadence. It rolls back, but stays outside the determinism
    /// hash because a phase mismatch is cosmetic and does not gate simulation.
    pub rounds_fired: u32,
}

/// The fuze mode the crew picked for each of a weapon's rounds, by index into [`Weapon::rounds`],
/// each an index into that round's fuze modes. It is read when the round is fired, not when it is
/// loaded.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct FuzePicks(pub Vec<u8>);

impl FuzePicks {
    /// Every round of a weapon on its fuze's default mode.
    pub(crate) fn of(rounds: &[WeaponRound]) -> Self {
        Self(rounds.iter().map(|round| round.round.fuze_mode).collect())
    }

    pub fn mode(&self, index: u8) -> u8 {
        *(self.0.get(usize::from(index)))
            .expect("a weapon has a pick for each of its rounds: built from them, or admitted")
    }

    /// With round `index` of `rounds` on the next mode of its fuze's list, wrapping; `None` where
    /// the fuze lists one mode or none.
    pub(crate) fn toggled(&self, rounds: &[WeaponRound], index: u8) -> Option<Self> {
        let modes = rounds[usize::from(index)].fuze_modes().len();
        (modes > 1).then(|| {
            let mut next = self.clone();
            next.0[usize::from(index)] = u8::try_from((usize::from(self.mode(index)) + 1) % modes)
                .expect("a fuze's modes are bounded to the wire's u8 where the round loads");
            next
        })
    }

    /// `self`, which a peer sent, picks a mode for each of `rounds`, and one its fuze lists.
    fn admit(&self, rounds: &[WeaponRound]) -> Result<(), ForeignGate> {
        let (sent, held) = (self.0.len(), rounds.len());
        if sent != held {
            return Err(ForeignGate::Kinds { sent, held });
        }
        let listed = |(round, mode): (&WeaponRound, &u8)| {
            // An inert round has the one mode it is on.
            usize::from(*mode) < round.fuze_modes().len().max(1)
        };
        if rounds.iter().zip(&self.0).all(listed) {
            Ok(())
        } else {
            Err(ForeignGate::NoSuchMode)
        }
    }
}

/// The fuze picks of every weapon slot, in the name-sorted slot order of
/// [`super::loading::WeaponGate`]. Only the authority writes it (`shooting::apply_picks`); it
/// replicates to the tank's own player beside the gate.
#[derive(Component, Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct WeaponFuzes {
    pub weapons: Vec<FuzePicks>,
}

impl WeaponFuzes {
    /// `self`, which a peer sent, is one a tank with `weapons`, in slot order, can be in.
    pub(crate) fn admit<'a>(
        &self,
        weapons: impl ExactSizeIterator<Item = &'a Weapon>,
    ) -> Result<(), ForeignGate> {
        let (sent, held) = (self.weapons.len(), weapons.len());
        if sent != held {
            return Err(ForeignGate::Weapons { sent, held });
        }
        (self.weapons.iter().zip(weapons))
            .try_for_each(|(picks, weapon)| picks.admit(&weapon.rounds))
    }
}

/// The muzzle of each of a tank's weapons, in slot order.
#[derive(Component, Clone, Debug)]
pub struct WeaponSlots(pub Vec<Entity>);

/// Tick-correlated servo integrator state in deterministic name-sorted [`super::ServoIndex`] order.
/// This is the complete minimal state needed to replay the fixed-step mechanism: each slot carries
/// its current angle, previous angle, and angular velocity. The authority's integrator only: it
/// never replicates, and a client replica holds `StreamedServoPose` instead (`tank::servo`).
#[derive(Component, Clone, PartialEq, Debug, Default)]
pub struct TankServos {
    pub states: Vec<ServoState>,
}

impl TankServos {
    pub(crate) fn for_count(count: usize) -> Self {
        Self {
            states: vec![ServoState::default(); count],
        }
    }
}

/// Local weapon rollback state lives on the replicated root. Children carry deterministic,
/// name-sorted indices into this vector and derive their transforms from the restored root state.
/// Servo state lives in the root's one servo integrator ([`TankServos`] on the authority).
#[derive(Component, Clone, PartialEq, Debug, Default)]
pub struct TankSim {
    pub weapons: Vec<WeaponState>,
}

/// This weapon's slot in [`TankSim::weapons`] — on the muzzle AND the recoiling barrel (both
/// actuate from the same weapon state), assigned at spawn in sorted-name order.
#[derive(Component, Clone, Copy)]
pub struct WeaponIndex(pub usize);

/// Compose tick-truth local transforms from the physics root. Simulation must not read
/// `GlobalTransform`, which belongs to the interpolated render frame. Returns `None` when the node
/// is no longer under `root`.
pub(crate) fn rig_world_pose<F: bevy::ecs::query::QueryFilter>(
    node: Entity,
    root: Entity,
    root_position: Vec3,
    root_rotation: Quat,
    parents: &Query<&ChildOf>,
    locals: &Query<&Transform, F>,
) -> Option<(Vec3, Quat)> {
    let mut chain = Vec::new();
    let mut entity = node;
    while entity != root {
        chain.push(entity);
        entity = parents.get(entity).ok()?.parent();
    }
    let mut position = root_position;
    let mut rotation = root_rotation;
    for &link in chain.iter().rev() {
        let local = locals.get(link).ok()?;
        position += rotation * local.translation;
        rotation *= local.rotation;
    }
    Some((position, rotation))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's damage model: the load gate must refuse indefinite hull tensors even when
    /// small off-diagonal terms fall below the eigensolver's absolute resolution.
    #[test]
    #[should_panic(expected = "rest-pose hull remainder must be finite and positive-definite")]
    fn fixed_hull_admission_refuses_a_small_indefinite_remainder() {
        // Fixture: the positive-diagonal indefinite case scaled by 1e-8 in inertia and 1e-4
        // in offset; these preserve its definiteness under the parallel-axis theorem.
        HullBody::new(
            "fixture.tank.ron",
            100.0,
            Vec3::ZERO,
            AngularInertia::new(Vec3::splat(100.0 * 1e-8)),
            TurretBody {
                mass: 10.0,
                angular_inertia: AngularInertia::new(Vec3::splat(10.0 * 1e-8)),
                centre_of_mass: Vec3::ZERO,
            },
            Transform::from_translation(Vec3::splat(1.7 * 1e-4)),
        );
    }

    /// The game's damage model: template admission must reject an impossible fixed hull before
    /// spawn. Positive diagonals alone miss an indefinite tensor; non-finite centres or moments
    /// must not become a solver body. Fixture: independently varied box moments and rest offsets.
    #[test]
    fn fixed_hull_admission_refuses_nonfinite_and_nonpositive_remainders() {
        let assembly = TurretBody {
            mass: 10.0,
            angular_inertia: AngularInertia::new(Vec3::splat(10.0)),
            centre_of_mass: Vec3::ZERO,
        };
        for (moments, offset) in [
            (Vec3::splat(10.0), Vec3::ZERO),        // Zero remainder.
            (Vec3::splat(9.0), Vec3::ZERO),         // Negative remainder.
            (Vec3::splat(100.0), Vec3::splat(1.7)), // Positive diagonal, indefinite tensor.
            (Vec3::splat(f32::INFINITY), Vec3::ZERO),
            (Vec3::splat(100.0), Vec3::splat(f32::NAN)),
        ] {
            let refusal = std::panic::catch_unwind(|| {
                HullBody::new(
                    "fixture.tank.ron",
                    100.0,
                    Vec3::ZERO,
                    AngularInertia::new(moments),
                    assembly,
                    Transform::from_translation(offset),
                )
            })
            .err()
            .expect("invalid rest-pose remainder must be refused before spawn");
            let message = refusal
                .downcast_ref::<String>()
                .expect("gate names the file and fix");
            for required in [
                "fixture.tank.ron",
                "mass/inertia_extents",
                "Center_Of_Mass",
                "turret.mass/inertia_extents",
                "rest position",
                "Reconcile",
            ] {
                assert!(message.contains(required), "missing {required}: {message}");
            }
        }
    }
}
