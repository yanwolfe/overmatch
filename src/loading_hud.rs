//! How the player sees the guns being loaded, as `.agents/docs/design/loading.md` has it: the
//! reticle ([`reticle`]) with the load's arc and its seconds, and the card at the bottom ([`card`])
//! with the shells of every kind, the pile of ready ones and the machine guns' belts.
//!
//! View only: it reads the controlled tank's gate at the client's weapon clock and writes UI nodes.

mod arc;
mod card;
mod look;
mod pictures;
mod reticle;

use std::collections::HashMap;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::battle_mode::Lineup;
use crate::damage::{Part, TankKnockedOut, TankVolumes, VolumeFacets, evaluate, part_facts};
use crate::flow::{Flow, InMatchSystems};
use crate::sim_tick::SimTick;
use crate::spec::FireCycle;
use crate::tank::loading::{BeltGate, LoadView, Racks, ShellSupply};
use crate::tank::{Controlled, TankRoot, Weapon, WeaponGate, WeaponGateState, WeaponIndex};
use crate::ui_font::UiFonts;

pub(crate) use card::top_px;

/// Mount the display. The mounting root owes it a [`crate::WeaponClock`], which every load is read at.
pub(crate) fn plugin(app: &mut App) {
    crate::flow::require(app, "loading_hud");
    look::get();
    app.add_plugins(reticle::plugin)
        .add_systems(Startup, check_icons)
        .add_systems(OnEnter(Flow::InMatch), card::spawn)
        .add_systems(
            Update,
            (card::fit, card::draw).chain().in_set(InMatchSystems),
        );
}

/// Refuse to start with a tank whose shells the card cannot show.
fn check_icons(lineup: Res<Lineup>) {
    for kind in lineup.kinds() {
        let shells = (kind.sheet().weapons.values())
            .filter(|weapon| matches!(weapon.fire_cycle, FireCycle::Single(_)))
            .flat_map(|weapon| &weapon.stowage);
        for entry in shells {
            pictures::check(&entry.round)
                .unwrap_or_else(|error| panic!("{}: {error}", kind.file()));
        }
    }
}

/// The controlled tank's guns, as its own player may see them.
#[derive(SystemParam)]
struct Guns<'w, 's> {
    clock: Res<'w, crate::WeaponClock>,
    tank:
        Query<'w, 's, (Entity, &'static TankVolumes), (With<Controlled>, Without<TankKnockedOut>)>,
    gates: Query<'w, 's, &'static WeaponGate>,
    weapons: Query<'w, 's, (&'static Weapon, &'static WeaponIndex, &'static TankRoot)>,
    facets: Query<'w, 's, VolumeFacets>,
}

/// One tank's guns at one instant.
struct Armed<'a> {
    tank: Entity,
    now: SimTick,
    /// In the order of their gates.
    weapons: Vec<(&'a Weapon, &'a WeaponGateState)>,
    quality: HashMap<Part, f32>,
}

/// The gun loaded shell by shell.
struct MainGun<'a> {
    weapon: &'a Weapon,
    supply: &'a ShellSupply,
    racks: &'a Racks,
    view: LoadView,
    can_fire: bool,
}

/// A gun fed from a belt.
struct Belt<'a> {
    gate: &'a BeltGate,
    size: u32,
    /// How far the change of its belt has come, 0 to 1, while there is one.
    change: Option<f32>,
    can_fire: bool,
    /// Its last round left no more than one cycle after the mechanism was ready again.
    firing: bool,
}

impl Guns<'_, '_> {
    /// `None` without a tank in play: before spawn, between possessions, and knocked out.
    fn armed(&self) -> Option<Armed<'_>> {
        let (tank, volumes) = crate::tank::controlled_one(self.tank.single())?;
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
            tank,
            now: self.clock.0,
            weapons: (weapons.into_iter())
                .map(|(slot, weapon)| (weapon, &gate.weapons[slot]))
                .collect(),
            quality: part_facts(volumes, &self.facets).quality,
        })
    }
}

impl<'a> Armed<'a> {
    fn can_fire(&self, weapon: &Weapon) -> bool {
        evaluate(&weapon.fire, &self.quality) > 0.0
    }

    /// The belt-fed guns, in the order of their gates.
    fn belts(&self) -> impl Iterator<Item = Belt<'a>> {
        (self.weapons.iter()).filter_map(|&(weapon, gate)| match (gate, &weapon.fire_cycle) {
            (
                WeaponGateState::Belt(gate),
                FireCycle::Automatic {
                    belt_size,
                    swap,
                    cyclic,
                    ..
                },
            ) => Some(Belt {
                gate,
                size: *belt_size,
                change: gate.changed(*swap, self.now),
                can_fire: self.can_fire(weapon),
                firing: gate.rounds < *belt_size
                    && !self.now.has_reached(gate.cycled.after(*cyclic)),
            }),
            _ => None,
        })
    }

    /// `None` on a tank armed with belts alone. A second such gun is not shown: no tank has one, and
    /// which of two the reticle speaks of is not decided.
    fn main_gun(&self) -> Option<MainGun<'a>> {
        self.weapons
            .iter()
            .find_map(|&(weapon, gate)| match (gate, &weapon.fire_cycle) {
                (WeaponGateState::Shells(supply), FireCycle::Single(racks)) => Some(MainGun {
                    weapon,
                    supply,
                    racks,
                    view: supply.view(racks, self.now, evaluate(&weapon.load, &self.quality)),
                    can_fire: self.can_fire(weapon),
                }),
                _ => None,
            })
    }
}

/// Where text stands about its place: its middle is at the place's height.
#[derive(Clone, Copy)]
enum Beside {
    Left,
    Middle,
    Right,
}

/// A line of the display's text, `px` high, at `place` from its parent's corner.
fn word(fonts: &UiFonts, px: f32, place: Vec2, beside: Beside) -> impl Bundle {
    let look = look::get();
    let share = match beside {
        Beside::Left => -100.0,
        Beside::Middle => -50.0,
        Beside::Right => 0.0,
    };
    (
        Text::default(),
        TextFont {
            font: fonts.hud.clone().into(),
            font_size: FontSize::Px(px),
            ..default()
        },
        TextLayout::no_wrap(),
        TextShadow {
            offset: Vec2::splat(look.word_shade_px.0),
            color: Color::BLACK.with_alpha(look.word_shade.0),
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(place.x),
            top: Val::Px(place.y),
            ..default()
        },
        UiTransform::from_translation(Val2::percent(share, -50.0)),
    )
}

fn ink(tone: f32) -> Color {
    Color::srgb_from_array(look::get().ink_srgb.0).with_alpha(tone)
}

fn amber(tone: f32) -> Color {
    Color::srgb_from_array(look::get().amber_srgb.0).with_alpha(tone)
}

/// Mount the card and the reticle without a tank to show, for the tests that lay the HUD out. The
/// card is as wide as the widest of the shipped tanks'.
#[cfg(test)]
pub(crate) fn mount_layout_test(app: &mut App) {
    app.add_systems(Startup, card::spawn_fixture);
}

/// What the arcs and the word under them take of the screen outside the sight, in UI pixels from its
/// middle, at the player's `size`.
#[cfg(test)]
pub(crate) fn reticle_box(size: crate::settings::ReticleSizePercent) -> Rect {
    reticle::reach(size)
}

/// Lay the fixture's card out as it stands in `mode`.
#[cfg(test)]
pub(crate) fn stand_in(world: &mut World, mode: crate::sight::SightMode) {
    card::move_fixture(world, mode);
}
