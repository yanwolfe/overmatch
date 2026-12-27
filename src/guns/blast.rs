//! What a shot gives the ear (`sfx`): its muzzle blast, resolved with the gun registry.

use super::muzzle::{MuzzleEnergy, MuzzleShape};
use crate::physical_laws::PhysicalLaws;

/// One shot's muzzle blast, view only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MuzzleBlast {
    /// J, finite and positive: what the powder's gas still holds once the shell has left.
    pub(crate) energy_j: f32,
    /// A muzzle brake throws much of it out sideways, toward the crew.
    pub(crate) brake: bool,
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
            - (1.0 + laws.propellant_lost_share) * shell.joules();
        if !(energy_j.is_finite() && energy_j > 0.0) {
            return Err(format!(
                "powder_kg is {powder_kg}, which leaves {energy_j} J once the shell has its {} J — \
                 author the charge that gives the shell its speed",
                shell.joules()
            ));
        }
        Ok(Self {
            energy_j,
            brake: shape == MuzzleShape::MuzzleBrake,
        })
    }

    /// FIXTURE DATA: a large gun's.
    #[cfg(test)]
    pub(crate) const fn fixture() -> Self {
        Self {
            energy_j: 6.0e6,
            brake: true,
        }
    }
}
