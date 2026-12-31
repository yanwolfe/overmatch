//! What a shot gives the eye (`vfx::blast`) and the ear (`sfx`): its muzzle blast, resolved with the gun
//! registry.

use serde::Deserialize;

use crate::physical_laws::PhysicalLaws;

/// How a gun's barrel ends, and so where its gas goes. The set the shipped guns need: a gun with another
/// muzzle adds its variant here and what it throws to `vfx::blast`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum MuzzleShape {
    /// Baffles turn most of the gas out sideways.
    MuzzleBrake,
    /// Open: all of the gas goes ahead.
    Plain,
    /// A cone breaks the gas up, so that it cools before it catches fire.
    FlashHider,
}

/// A shot's muzzle energy, J: finite and positive by its one constructor.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(super) struct MuzzleEnergy(f32);

/// Which input left a shot without a muzzle energy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MuzzleEnergyError {
    Mass(f32),
    Speed(f32),
    Energy { mass: f32, speed: f32 },
}

impl MuzzleEnergy {
    /// Half of `mass_kg` times `speed_mps` squared, or the input that is not finite and positive.
    pub(super) fn of(mass_kg: f32, speed_mps: f32) -> Result<Self, MuzzleEnergyError> {
        if !(mass_kg.is_finite() && mass_kg > 0.0) {
            return Err(MuzzleEnergyError::Mass(mass_kg));
        }
        if !(speed_mps.is_finite() && speed_mps > 0.0) {
            return Err(MuzzleEnergyError::Speed(speed_mps));
        }
        let joules = (0.5 * f64::from(mass_kg) * f64::from(speed_mps).powi(2)) as f32;
        if !(joules.is_finite() && joules > 0.0) {
            return Err(MuzzleEnergyError::Energy {
                mass: mass_kg,
                speed: speed_mps,
            });
        }
        Ok(Self(joules))
    }
}

/// One shot's muzzle blast, view only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MuzzleBlast {
    /// J, finite and positive: what the powder's gas still holds once the shell has left.
    pub(crate) energy_j: f32,
    pub(crate) shape: MuzzleShape,
}

impl MuzzleBlast {
    /// The blast of `powder_kg` that gave its shell `shell`, or why it leaves none.
    pub(super) fn of(
        powder_kg: f32,
        shell: MuzzleEnergy,
        shape: MuzzleShape,
    ) -> Result<Self, String> {
        let laws = PhysicalLaws::shipped();
        let energy_j = powder_kg * laws.propellant_energy_j_per_kg
            - (1.0 + laws.propellant_lost_share) * shell.0;
        if !(energy_j.is_finite() && energy_j > 0.0) {
            return Err(format!(
                "powder_kg is {powder_kg}, which leaves {energy_j} J once the shell has its {} J — \
                 author the charge that gives the shell its speed",
                shell.0
            ));
        }
        Ok(Self { energy_j, shape })
    }

    /// Whether a muzzle brake throws much of it out sideways, toward the crew.
    pub(crate) fn braked(self) -> bool {
        self.shape == MuzzleShape::MuzzleBrake
    }

    /// FIXTURE DATA: a large gun's.
    #[cfg(test)]
    pub(crate) const fn fixture() -> Self {
        Self {
            energy_j: 6.0e6,
            shape: MuzzleShape::MuzzleBrake,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A blast is what the shell, and the barrel with it, left of the powder: a faster shell from the
    /// same charge sounds quieter and flashes less. A mutant that takes the powder for the blast fails.
    #[test]
    fn a_blast_is_what_the_shell_left_of_the_powder() {
        let laws = PhysicalLaws::shipped();
        // Fixture: 2 kg of powder behind 10 kg at 600 m/s, which is 1.8 MJ.
        let shell = MuzzleEnergy::of(10.0, 600.0).unwrap();
        let took_j = 1.8e6 * (1.0 + laws.propellant_lost_share);
        let left_j = 2.0 * laws.propellant_energy_j_per_kg - took_j;
        let blast = MuzzleBlast::of(2.0, shell, MuzzleShape::Plain).unwrap();
        assert!((blast.energy_j / left_j - 1.0).abs() < 1e-5, "{blast:?}");
    }

    /// The energy's inputs are refused, naming which, rather than drawing a zero or NaN flash: the
    /// gun registry turns each into a load error naming the round's or the gun's file. The two energies are
    /// past the largest and under the least that is a number.
    #[test]
    fn a_shot_without_a_mass_or_a_speed_has_no_energy() {
        assert_eq!(
            MuzzleEnergy::of(0.0, 700.0),
            Err(MuzzleEnergyError::Mass(0.0))
        );
        assert!(matches!(
            MuzzleEnergy::of(f32::NAN, 700.0),
            Err(MuzzleEnergyError::Mass(_))
        ));
        assert_eq!(
            MuzzleEnergy::of(1.0, -1.0),
            Err(MuzzleEnergyError::Speed(-1.0))
        );
        for (mass, speed) in [(1e30, 1e5), (1e-30, 1e-10)] {
            assert!(matches!(
                MuzzleEnergy::of(mass, speed),
                Err(MuzzleEnergyError::Energy { .. })
            ));
        }
        assert_eq!(MuzzleEnergy::of(2.0, 10.0), Ok(MuzzleEnergy(100.0)));
    }
}
