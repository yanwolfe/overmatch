//! The controlled tank's guns at one instant, as its own player may see and hear them: read by the
//! display ([`crate::loading_hud`]) and by the sound of the loader at work (`crate::sfx`).

use std::collections::HashMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::damage::{Part, TankKnockedOut, TankVolumes, VolumeFacets, evaluate, part_facts};
use crate::sim_tick::SimTick;
use crate::spec::FireCycle;
use crate::tank::loading::{BeltGate, CrewWork, LoadView, OF_ITS_CYCLE, Racks, ShellSupply};
use crate::tank::{Controlled, TankRoot, Weapon, WeaponGate, WeaponGateState, WeaponIndex};

/// The controlled tank's guns, as its own player may see them.
#[derive(SystemParam)]
pub(crate) struct Guns<'w, 's> {
    clock: Res<'w, crate::WeaponClock>,
    tank:
        Query<'w, 's, (Entity, &'static TankVolumes), (With<Controlled>, Without<TankKnockedOut>)>,
    gates: Query<'w, 's, &'static WeaponGate>,
    weapons: Query<'w, 's, (&'static Weapon, &'static WeaponIndex, &'static TankRoot)>,
    facets: Query<'w, 's, VolumeFacets>,
}

/// One tank's guns at one instant.
pub(crate) struct Armed<'a> {
    pub(crate) now: SimTick,
    /// In the order of their gates.
    pub(crate) weapons: Vec<(&'a Weapon, &'a WeaponGateState)>,
    /// The belt rounds beside the guns.
    pub(crate) spare: u32,
    pub(crate) quality: HashMap<Part, f32>,
}

/// The gun loaded shell by shell.
pub(crate) struct MainGun<'a> {
    pub(crate) weapon: &'a Weapon,
    pub(crate) supply: &'a ShellSupply,
    pub(crate) racks: &'a Racks,
    pub(crate) view: LoadView,
    pub(crate) can_fire: bool,
}

/// A gun fed from a belt.
pub(crate) struct Belt<'a> {
    pub(crate) gate: &'a BeltGate,
    /// The rounds of a whole one.
    pub(crate) unit: u32,
    /// How far the change of its belt has come, 0 to 1, while there is one.
    pub(crate) change: Option<f32>,
    /// Dry, with a belt to spare and nobody to put it on.
    pub(crate) waits: bool,
    pub(crate) can_fire: bool,
    /// Its last round left no more than one cycle after the mechanism was ready again.
    pub(crate) firing: bool,
}

impl Guns<'_, '_> {
    /// `None` without a tank in play: before spawn, between possessions, and knocked out.
    pub(crate) fn tank(&self) -> Option<(Entity, &TankVolumes)> {
        crate::tank::controlled_one(self.tank.single())
    }

    /// `None` as [`Self::tank`].
    pub(crate) fn armed(&self) -> Option<Armed<'_>> {
        let (tank, volumes) = self.tank()?;
        let gate = self
            .gates
            .get(tank)
            .expect("complete tank roots carry their weapon gate");
        let mut weapons: Vec<_> = (self.weapons.iter())
            .filter(|(_, _, root)| root.0 == tank)
            .map(|(weapon, slot, _)| (slot.0, weapon))
            .collect();
        weapons.sort_by_key(|(slot, _)| *slot);
        Some(Armed {
            now: self.clock.0,
            weapons: (weapons.into_iter())
                .map(|(slot, weapon)| (weapon, &gate.weapons[slot]))
                .collect(),
            spare: gate.spare,
            quality: part_facts(volumes, &self.facets).quality,
        })
    }
}

impl<'a> Armed<'a> {
    fn can_fire(&self, weapon: &Weapon) -> bool {
        evaluate(&weapon.fire, &self.quality) > 0.0
    }

    /// The belt-fed guns, in the order of their gates.
    pub(crate) fn belts(&self) -> impl Iterator<Item = Belt<'a>> {
        self.weapons.iter().filter_map(|&(weapon, gate)| {
            Belt::of(weapon, gate, self.spare, self.now, self.can_fire(weapon))
        })
    }

    /// The units to spare, a rest of one counted whole; `None` on a tank without belts.
    pub(crate) fn spare_units(&self) -> Option<u32> {
        self.belts()
            .next()
            .map(|belt| self.spare.div_ceil(belt.unit))
    }

    /// `None` on a tank armed with belts alone. The sheet's gate refuses a second such gun.
    pub(crate) fn main_gun(&self) -> Option<MainGun<'a>> {
        self.weapons.iter().find_map(|&(weapon, gate)| {
            let load = evaluate(&weapon.load, &self.quality);
            MainGun::of(weapon, gate, self.now, load, self.can_fire(weapon))
        })
    }
}

impl<'a> Belt<'a> {
    /// `None` for a gun loaded shell by shell.
    pub(crate) fn of(
        weapon: &Weapon,
        gate: &'a WeaponGateState,
        spare: u32,
        now: SimTick,
        can_fire: bool,
    ) -> Option<Self> {
        match (gate, &weapon.fire_cycle) {
            (
                WeaponGateState::Belt(gate),
                &FireCycle::Automatic {
                    unit,
                    change,
                    cyclic,
                    ..
                },
            ) => Some(Self {
                gate,
                unit,
                change: gate.changed(change, now),
                // A change begins the tick after the last shot, well inside the gun's cycle.
                waits: gate.rounds == 0
                    && spare > 0
                    && now.has_reached(gate.cycled)
                    && !matches!(gate.change, Some(CrewWork::Running { .. })),
                can_fire,
                firing: gate.rounds < unit && !now.has_reached(gate.cycled.after(cyclic)),
            }),
            (WeaponGateState::Shells(_), FireCycle::Single(_)) => None,
            _ => panic!("{OF_ITS_CYCLE}"),
        }
    }
}

impl<'a> MainGun<'a> {
    /// `None` for a gun fed from a belt. `load` is the rate its load is served at.
    pub(crate) fn of(
        weapon: &'a Weapon,
        gate: &'a WeaponGateState,
        now: SimTick,
        load: f32,
        can_fire: bool,
    ) -> Option<Self> {
        match (gate, &weapon.fire_cycle) {
            (WeaponGateState::Shells(supply), FireCycle::Single(racks)) => Some(Self {
                weapon,
                supply,
                racks,
                view: supply.view(racks, now, load),
                can_fire,
            }),
            (WeaponGateState::Belt(_), FireCycle::Automatic { .. }) => None,
            _ => panic!("{OF_ITS_CYCLE}"),
        }
    }
}

/// A shipped tank's main gun, put through its states for the tests of what each shows.
#[cfg(test)]
pub(crate) struct GunFixture {
    pub(crate) weapon: Weapon,
    /// Of that gun alone.
    pub(crate) gate: WeaponGate,
    pub(crate) now: SimTick,
}

#[cfg(test)]
impl GunFixture {
    pub(crate) fn new() -> Self {
        let body = crate::kind::fixture().body();
        let weapon = (body.weapons())
            .find(|weapon| matches!(weapon.fire_cycle, FireCycle::Single(_)))
            .expect("a shipped tank has a gun loaded by shells");
        let load = vec![2; weapon.rounds.len()];
        Self {
            weapon: weapon.clone(),
            gate: WeaponGate {
                weapons: vec![WeaponGateState::stowed(&weapon.fire_cycle, &load)],
                spare: 0,
            },
            now: SimTick::new(0),
        }
    }

    pub(crate) fn racks(&self) -> &Racks {
        match &self.weapon.fire_cycle {
            FireCycle::Single(racks) => racks,
            FireCycle::Automatic { .. } => unreachable!("chosen for its shells"),
        }
    }

    pub(crate) fn fire(&mut self) {
        self.gate.weapons[0] = self.gate.weapons[0].fired(&self.weapon, self.now, |_| 1.0);
    }

    pub(crate) fn pick(&mut self, kind: u8) {
        self.gate.weapons[0] = (self.gate.weapons[0])
            .picked(&self.weapon, self.now, kind, |_| 1.0)
            .expect("the pick changes something");
    }

    pub(crate) fn work(&mut self, ticks: u32, rate: f32) {
        for _ in 0..ticks {
            self.now = self.now.after(crate::sim_tick::TickSpan::ONE);
            let mut crew = crate::damage::CrewAtWork::new(|_| rate);
            if let Some(next) = self.gate.worked(&[&self.weapon], self.now, &mut crew) {
                self.gate = next;
            }
        }
    }

    pub(crate) fn seen(&self, load: f32, can_fire: bool) -> MainGun<'_> {
        MainGun::of(
            &self.weapon,
            &self.gate.weapons[0],
            self.now,
            load,
            can_fire,
        )
        .expect("chosen for its shells")
    }
}
