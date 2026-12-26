//! The game's damage-model view: controlled-tank crew, weapon and repair status, and swap selection.
//!
//! UI selection emits [`CrewSwap`]; simulation validates and executes the swap.

use bevy::prelude::*;

use crate::command::{Bindings, CrewSwap, TankCommand, TankDeviceSet};
use crate::damage::{
    Capability, CrewStation, Crewman, Dead, PendingSwap, TankCapabilities, TankKnockedOut,
    TankVolumes, VolumeFacets, VolumeOf, evaluate, part_facts,
};
use crate::flow::{Flow, FlowScoped, InMatchSystems, MatchResourceExt};
use crate::sim_tick::{SimTick, TickSpan};
use crate::spec::FireCycle;
use crate::tank::loading::BeltGate;
use crate::tank::{
    Controlled, FuzePicks, TankRoot, Weapon, WeaponFuzes, WeaponGate, WeaponGateState, WeaponIndex,
    WeaponRound,
};
use crate::ui_font::{PANEL_BG, TEXT, UiFonts, set_text};

/// The controlled tank's crew bar: one cell per seat, driven by the Alt + `1`–`5` swap input.
#[derive(Component)]
pub(crate) struct CrewBarText;

/// The controlled tank's vitals panel (top-left corner): crew count, capability, belts, fuze mode
/// and modules. The main gun's loading is `loading_hud`'s.
#[derive(Component)]
pub(crate) struct StatusPanelText;

/// Crew-bar selection: the seat tapped as the swap *source*, awaiting a target.
#[derive(Resource, Default)]
struct CrewSelect {
    source: Option<CrewStation>,
}

/// Mount the crew bar + vitals panel.
///
/// CONTRACT: the mounting root owes this plugin a [`crate::WeaponClock`], which a belt's change is
/// counted down against; the game gets it from `shooting::plugin` and the net client/server from
/// `net::protocol`.
pub fn plugin(app: &mut App) {
    crate::flow::require(app, "crew_ui");
    app.init_match_resource::<CrewSelect>()
        .add_systems(OnEnter(Flow::InMatch), (spawn_crew_bar, spawn_status_panel))
        .add_systems(
            Update,
            (
                crew_swap_input.in_set(TankDeviceSet),
                update_crew_bar,
                update_status_panel,
            )
                .in_set(InMatchSystems),
        );
}

pub(crate) fn spawn_crew_bar(mut commands: Commands, fonts: Res<UiFonts>) {
    // Bottom-left — one cell per seat, driven by `update_crew_bar`.
    commands.spawn((
        FlowScoped(Flow::InMatch),
        CrewBarText,
        crate::hud::HudDock::Fixed,
        Text::new(""),
        TextFont {
            // Regular: a dense multi-cell seat readout.
            font: fonts.body.clone().into(),
            font_size: FontSize::Px(15.0),
            ..default()
        },
        TextColor(Color::srgb(0.92, 0.94, 0.78)),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(10.0),
            left: Val::Px(10.0),
            ..default()
        },
    ));
}

pub(crate) fn spawn_status_panel(mut commands: Commands, fonts: Res<UiFonts>) {
    commands.spawn((
        StatusPanelText,
        crate::hud::TopHudSlot::Status,
        Text::new(""),
        TextFont {
            // Regular: a dense multi-line stat block.
            font: fonts.body.clone().into(),
            font_size: FontSize::Px(crate::hud::look().status_font_px.0),
            ..default()
        },
        TextColor(TEXT),
        Node {
            justify_self: JustifySelf::Start,
            max_width: Val::Percent(100.0),
            padding: UiRect::all(Val::Px(crate::hud::look().status_padding_px.0)),
            border_radius: BorderRadius::all(Val::Px(crate::hud::look().status_radius_px.0)),
            ..default()
        },
        BackgroundColor(PANEL_BG),
    ));
}

/// A belt-fed weapon's state in a word: a weapon that cannot fire says so before any countdown, and
/// a change nobody is there to make counts nothing down.
fn belt_status(belt: &BeltGate, swap: TickSpan, now: SimTick, no_fire: bool) -> String {
    if no_fire {
        return "no-fire".to_string();
    }
    if belt.change.is_none() {
        return format!("{} rds", belt.rounds);
    }
    match belt.change_secs(swap, now) {
        Some(secs) => format!("SWAP {secs:.1}s"),
        None => "SWAP PAUSED".to_string(),
    }
}

/// The fuze mode of round `index`, by name, while its fuze lists more than one.
fn fuze_line(rounds: &[WeaponRound], fuzes: &FuzePicks, index: u8) -> Option<String> {
    let round = rounds.get(usize::from(index))?;
    let modes = Some(round.fuze_modes()).filter(|modes| modes.len() > 1)?;
    let mode = &modes[usize::from(fuzes.mode(rounds, index)?)];
    Some(format!("{} [{}]", round.name, mode.name))
}

/// The game's damage model: a reduced module names the rate its consumers use
/// ([`crate::damage::module_quality`]); one that still supplies whole reads REDUCED, so the
/// shortage repair acts on stays visible.
fn module_status(
    supply: crate::damage::ModuleSupply,
    health: &crate::ballistics::ComponentHealth,
    repair: &crate::damage::repair::ModuleRepair,
) -> String {
    match repair.fraction(health) {
        Some(fraction) => format!("REPAIR {:.0}%", (fraction * 100.0).floor()),
        None if health.is_empty() => "OUT OF ACTION".to_owned(),
        None if health.held() < health.capacity() => {
            let rate = crate::damage::module_quality(supply, health);
            if rate < 1.0 {
                format!("RATE {}%", served_percent(rate))
            } else {
                "REDUCED".to_owned()
            }
        }
        None => "READY".to_owned(),
    }
}

/// A served share as a whole percent the player can act on: a share that still serves never
/// reads 0, and one short of whole never reads 100.
fn served_percent(share: f32) -> i32 {
    let percent = (share * 100.0).round() as i32;
    if share <= 0.0 {
        0
    } else if share >= 1.0 {
        100
    } else {
        percent.clamp(1, 99)
    }
}

/// Render the controlled tank's vitals card: crew available/total, the served Drive task rate,
/// each belt ([`belt_status`]), the fuze mode the next load is fired in ([`fuze_line`]), and module
/// repair progress and readiness.
/// A pure view over the controlled tank's local components.
#[expect(
    clippy::too_many_arguments,
    reason = "a view over the controlled tank's crew, weapons, gates and clocks, writing one panel"
)]
fn update_status_panel(
    tank: Query<
        (
            Entity,
            &TankVolumes,
            &TankCapabilities,
            Option<&TankKnockedOut>,
            &crate::command::ParsedTankCommand,
        ),
        With<Controlled>,
    >,
    seats: Query<(Option<&Dead>, &VolumeOf), With<CrewStation>>,
    weapons: Query<(&Weapon, &WeaponIndex, &TankRoot)>,
    // The authority's state; on a client, the owner's replicated copy.
    gates: Query<(&WeaponGate, &WeaponFuzes)>,
    weapon_clock: Res<crate::WeaponClock>,
    modules: Query<
        (
            &Name,
            &crate::damage::ModuleSupply,
            &crate::ballistics::ComponentHealth,
            &crate::damage::repair::ModuleRepair,
        ),
        crate::damage::repair::Modules,
    >,
    facets: Query<VolumeFacets>,
    mut panel: Query<(&mut Text, &mut Visibility), With<StatusPanelText>>,
) {
    let (mut text, mut visibility) = panel
        .single_mut()
        .expect("crew UI mounts exactly one status panel for the match");
    // No local rig before spawn or between possessions: hide the card and its background.
    let Some((tank, volumes, caps, knocked_out, command)) =
        crate::tank::controlled_one(tank.single())
    else {
        set_text(text.reborrow(), "");
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);

    // Crew active/total: this tank's seats, a seat down when flagged `Dead` (the notion the crew bar
    // draws too).
    let mut total = 0;
    let mut alive = 0;
    for (dead, owner) in &seats {
        if owner.tank() == tank {
            total += 1;
            if dead.is_none() {
                alive += 1;
            }
        }
    }

    // The game's damage model: the selector supplies one task rate to the sim and HUD;
    // served throughput masks unstaffed controls; brake holds remain separate intent facts.
    let quality = part_facts(volumes, &facets).quality;
    let target = crate::track::sim::drive_target(command, Some(volumes), Some(caps), &facets);
    let drive_line = drive_rate_line(&target);

    let mut armed: Vec<_> = (weapons.iter())
        .filter(|(_, _, root)| root.0 == tank)
        .collect();
    armed.sort_by_key(|(_, slot, _)| slot.0);
    let mut weapon_lines = String::new();
    for (weapon, slot, _) in armed {
        let (gate, fuzes) = gates
            .get(tank)
            .expect("complete tank roots carry their weapon gate and fuzes");
        let state = &gate.weapons[slot.0];
        if let (WeaponGateState::Belt(belt), FireCycle::Automatic { swap, .. }) =
            (state, &weapon.fire_cycle)
        {
            let no_fire = evaluate(&weapon.fire, &quality) <= 0.0;
            let status = belt_status(belt, *swap, weapon_clock.0, no_fire);
            weapon_lines.push_str(&format!("\n{}: {status}", weapon.name));
        }
        if let Some(line) = fuze_line(&weapon.rounds, &fuzes.weapons[slot.0], state.next()) {
            weapon_lines.push_str(&format!("\n{line}"));
        }
    }

    let state = knocked_out
        .map(|ko| format!("KNOCKED OUT ({})", ko.reason.label()))
        .unwrap_or_else(|| "ALIVE".to_string());

    // The tank also owns armor, crew and ammunition volumes; only module functions get rows.
    let mut module_rows: Vec<_> = volumes
        .iter()
        .filter_map(|volume| {
            modules
                .get(volume)
                .ok()
                .map(|(name, supply, health, repair)| {
                    let status = module_status(*supply, health, repair);
                    (name.as_str(), format!("\n{name}: {status}"))
                })
        })
        .collect();
    module_rows.sort_by_key(|(name, _)| *name);
    let repairing = volumes.iter().any(|volume| {
        modules
            .get(volume)
            .is_ok_and(|(_, _, _, repair)| repair.elapsed.is_some())
    });
    let repair_line = if knocked_out.is_some() {
        "\nRepair unavailable"
    } else if repairing {
        "\nRepairing"
    } else {
        ""
    };
    let module_lines: String = module_rows.into_iter().map(|(_, row)| row).collect();
    let card = format!(
        "{state}\nCrew {alive}/{total}\n{drive_line}{weapon_lines}{repair_line}{module_lines}",
    );
    set_text(text.reborrow(), &card);
}

/// The game's damage model: the HUD names the same task rate that the simulation consumes.
/// A hold keeps served throughput; unstaffed controls serve zero even with an available task path.
pub(crate) fn drive_rate_line(target: &crate::track::drive::DriveTarget) -> String {
    format!(
        "{} rate {}%",
        Capability::Drive.label(),
        served_percent(target.supply.served_task_rate())
    )
}

/// Alt + `1`–`5` crew-bar input for the controlled tank (the bare keys pick shells,
/// [`Bindings::picked_round`]): tap a seat to select it as the swap source, tap
/// a second to command the swap; re-tapping the source (or any seat while a swap is mid-flight)
/// cancels. Selection is client-side state; only the resolved [`CrewSwap`] intent goes on the
/// command — the sim starts (and validates) the actual swap. In [`TankDeviceSet`].
fn crew_swap_input(
    keys: Res<ButtonInput<KeyCode>>,
    bindings: Res<Bindings>,
    mut select: ResMut<CrewSelect>,
    mut tank: Query<(Entity, Option<&PendingSwap>, &mut TankCommand), With<Controlled>>,
    seats: Query<(Entity, &CrewStation, &VolumeOf)>,
) {
    const DIGITS: [KeyCode; 5] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
    ];
    if !keys.any_pressed(bindings.crew_modifier) {
        return;
    }
    let Some(slot) = DIGITS.iter().position(|k| keys.just_pressed(*k)) else {
        return;
    };
    let Some((tank, pending, mut command)) = crate::tank::controlled_one(tank.single_mut()) else {
        return;
    };

    // Seats for this tank in enum (slot) order.
    let mut ordered: Vec<CrewStation> = seats
        .iter()
        .filter(|(_, _, owner)| owner.tank() == tank)
        .map(|(_, s, _)| *s)
        .collect();
    ordered.sort();
    let Some(&seat_station) = ordered.get(slot) else {
        return;
    };

    // Any tap while a swap is in flight cancels it.
    if pending.is_some() {
        command.crew_swap = Some(CrewSwap::Cancel);
        select.source = None;
        return;
    }

    match select.source {
        None => select.source = Some(seat_station),
        Some(src) if src == seat_station => select.source = None, // re-tap = deselect
        Some(src) => {
            command.crew_swap = Some(CrewSwap::Start(src, seat_station));
            select.source = None;
        }
    }
}

/// Render the controlled tank's crew bar: `Alt+N: Seat` per seat in enum order, plus the occupant (when
/// foreign) and an out-of-action mark. The selected source is bracketed `[..]`; a pending swap marks both seats
/// `~..~` and shows its countdown.
fn update_crew_bar(
    select: Res<CrewSelect>,
    tank: Query<(Entity, Option<&PendingSwap>), With<Controlled>>,
    seats: Query<(Entity, &CrewStation, &Crewman, Option<&Dead>, &VolumeOf)>,
    mut bar: Query<&mut Text, With<CrewBarText>>,
) {
    let mut text = bar
        .single_mut()
        .expect("crew UI mounts exactly one crew bar for the match");
    let Some((tank, pending)) = crate::tank::controlled_one(tank.single()) else {
        set_text(text.reborrow(), "");
        return;
    };

    let mut ordered: Vec<(Entity, CrewStation, Crewman, bool)> = seats
        .iter()
        .filter(|(_, _, _, _, owner)| owner.tank() == tank)
        .map(|(e, s, c, dead, _)| (e, *s, *c, dead.is_some()))
        .collect();
    ordered.sort_by_key(|(_, s, _, _)| *s);

    let cells: Vec<String> = ordered
        .iter()
        .enumerate()
        .map(|(i, (entity, seat, crewman, dead))| {
            // Notes after the seat name: who is actually manning it (when foreign), and whether the
            // station is out of action — e.g. "Loader (Commander, out of action)".
            let mut notes: Vec<&str> = Vec::new();
            if crewman.home != *seat {
                notes.push(crewman.home.label());
            }
            if *dead {
                notes.push("out of action");
            }
            let detail = if notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", notes.join(", "))
            };
            let mut cell = format!("Alt+{}: {}{}", i + 1, seat.label(), detail);
            if select.source == Some(*seat) {
                cell = format!("[{cell}]");
            }
            if let Some(ps) = pending
                && (*entity == ps.a || *entity == ps.b)
            {
                cell = format!("~{cell}~");
            }
            cell
        })
        .collect();

    let prefix = match pending {
        Some(ps) => format!("SWAP {:.1}s   ", ps.remaining.max(0.0)),
        None => String::new(),
    };
    set_text(text.reborrow(), &format!("{prefix}{}", cells.join("    ")));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's damage model: the mounted panel shows served Drive work for unstaffed
    /// Backup paths and staffed phase holds, rather than recomposing its sources.
    /// Fixture: ten-point source pools and an independent Commander Backup path.
    #[test]
    fn drive_rate_readout_uses_the_consumed_task_rate() {
        use crate::ballistics::ComponentHealth;
        use crate::command::ParsedTankCommand;
        use crate::damage::{
            ControlStaffing, FunctionRole, GradedGroup, Group, ModuleSupply, Part,
        };
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.insert_resource(crate::WeaponClock(crate::sim_tick::SimTick::new(0)));
        // Fixture: capture hides the HUD root; showing its card must inherit that decision.
        let root = world.spawn(Visibility::Hidden).id();
        let panel = world
            .spawn((
                StatusPanelText,
                Text::new(""),
                Visibility::Visible,
                ChildOf(root),
            ))
            .id();
        let tank = world
            .spawn((
                Controlled,
                TankCapabilities {
                    requirements: [(
                        Capability::Drive,
                        vec![Group::Graded(GradedGroup::Backup(vec![
                            (1.0, vec![Part::Driver, Part::Transmission]),
                            (0.6, vec![Part::Commander, Part::Engine]),
                        ]))],
                    )]
                    .into(),
                    drive_controls: ControlStaffing::Any(vec![vec![CrewStation::Driver]]),
                },
                ParsedTankCommand::hold(),
            ))
            .id();
        let driver = world
            .spawn((
                CrewStation::Driver,
                Crewman {
                    home: CrewStation::Driver,
                },
                VolumeOf(tank),
            ))
            .id();
        world.spawn((
            CrewStation::Commander,
            Crewman {
                home: CrewStation::Commander,
            },
            VolumeOf(tank),
        ));
        for (role, supply, held) in [
            (FunctionRole::Transmission, ModuleSupply::Held, 5),
            (FunctionRole::Engine, ModuleSupply::Whole, 10),
        ] {
            world.spawn((
                role,
                supply,
                ComponentHealth::holding(10, held * crate::ballistics::POOL_UNITS_PER_HP),
                VolumeOf(tank),
            ));
        }
        for staffed in [false, true] {
            if staffed {
                world.entity_mut(driver).remove::<Dead>();
            } else {
                world.entity_mut(driver).insert(Dead);
            }
            for command in [
                ParsedTankCommand::hold(),
                ParsedTankCommand::try_from(TankCommand {
                    throttle: 1.0,
                    ..default()
                })
                .unwrap(),
            ] {
                world.entity_mut(tank).insert(command);
                world.run_system_once(update_status_panel).unwrap();
                let text = &world.get::<Text>(panel).unwrap().0;
                let expected = if staffed {
                    "Drive rate 60%"
                } else {
                    "Drive rate 0%"
                };
                assert!(text.contains(expected), "{text}");
                assert_eq!(
                    *world.get::<Visibility>(panel).unwrap(),
                    Visibility::Inherited
                );
            }
        }
        world.entity_mut(tank).remove::<Controlled>();
        world.run_system_once(update_status_panel).unwrap();
        assert!(world.get::<Text>(panel).unwrap().0.is_empty());
        assert_eq!(*world.get::<Visibility>(panel).unwrap(), Visibility::Hidden);
    }

    /// The game's damage model: the player must see a reduced module's rate rather than READY,
    /// and a reduced engine, which still supplies whole (playtest fork F20), as REDUCED rather
    /// than a rate it does not serve. Fixture: 14 of 142 HP, whose held share rounds to ten
    /// percent.
    #[test]
    fn a_reduced_module_row_names_its_rate() {
        use crate::damage::ModuleSupply;
        let health = crate::ballistics::ComponentHealth::holding(
            142,
            14 * crate::ballistics::POOL_UNITS_PER_HP,
        );
        let row = |supply| {
            module_status(
                supply,
                &health,
                &crate::damage::repair::ModuleRepair::default(),
            )
        };
        assert_eq!(row(ModuleSupply::Held), "RATE 10%");
        assert_eq!(row(ModuleSupply::Whole), "REDUCED");
    }

    /// The game's damage model: a module that still serves must not read as out of action, and
    /// one below capacity must not read as whole, since repair and driving both act on that
    /// difference. Fixture: 1 and 335 of 336 HP.
    #[test]
    fn a_rate_names_a_serving_pool_above_zero_and_a_short_one_below_whole() {
        let row = |held: u32| {
            module_status(
                crate::damage::ModuleSupply::Held,
                &crate::ballistics::ComponentHealth::holding(
                    336,
                    held * crate::ballistics::POOL_UNITS_PER_HP,
                ),
                &crate::damage::repair::ModuleRepair::default(),
            )
        };
        assert_eq!(row(1), "RATE 1%");
        assert_eq!(row(335), "RATE 99%");
        assert_eq!(served_percent(0.0), 0);
        assert_eq!(served_percent(1.0), 100);
    }

    /// The game's damage model: integer pool units retain a one-unit shortage above f32's
    /// exact integer range, so the player still sees the module needs repair.
    #[test]
    fn one_unit_short_is_never_whole() {
        // Fixture: one pool unit short of an admitted 20,000 HP pool.
        let health = crate::ballistics::ComponentHealth::holding(20_000, 19_999_999);
        let share = crate::damage::module_share(&health);
        assert!(share < 1.0);
        assert_eq!(served_percent(share), 99);
        assert_eq!(
            module_status(
                crate::damage::ModuleSupply::Held,
                &health,
                &crate::damage::repair::ModuleRepair::default()
            ),
            "RATE 99%"
        );
    }

    /// The game's damage model: a dry belt whose crew is out of action must not tease a countdown
    /// that never ends, whether the weapon cannot fire or only its change waits. Fixture: a change
    /// begun at tick 0 at half speed, and one nobody can go on with.
    #[test]
    fn a_belt_counts_down_only_while_somebody_changes_it() {
        use crate::tank::loading::CrewWork;
        let swap = TickSpan::from_secs(3.0).expect("a fixture span");
        let now = SimTick::new(0);
        let belt = |rounds, change| BeltGate {
            rounds,
            cycled: now,
            change,
        };
        let changing = belt(0, Some(CrewWork::begun(now, 0.5)));
        let waiting = belt(0, Some(CrewWork::begun(now, 0.0)));
        assert_eq!(belt_status(&changing, swap, now, false), "SWAP 6.0s");
        assert_eq!(belt_status(&waiting, swap, now, false), "SWAP PAUSED");
        assert_eq!(belt_status(&changing, swap, now, true), "no-fire");
        assert_eq!(belt_status(&belt(12, None), swap, now, false), "12 rds");
    }

    /// The game's damage model: the crew steers the toggle by the mode this line names, so it
    /// names the pick, or the default before any, and stays away for a round with one mode.
    #[test]
    fn the_readout_names_a_pickable_fuze_mode() {
        let rounds = ["88mm_APHE_ring", "88mm_HE"]
            .map(|key| WeaponRound::resolve(key).expect("a shipped round"));
        assert_eq!(rounds[0].fuze_modes().len(), 1, "fixture: a one-mode fuze");
        let modes = rounds[1].fuze_modes();
        let named = |mode: usize| Some(format!("{} [{}]", rounds[1].name, modes[mode].name));
        let mut picks = FuzePicks::default();
        assert_eq!(fuze_line(&rounds, &picks, 0), None);
        let default = usize::from(rounds[1].round.fuze_mode);
        assert_eq!(fuze_line(&rounds, &picks, 1), named(default));
        picks.toggle(&rounds, 1);
        assert_eq!(
            fuze_line(&rounds, &picks, 1),
            named((default + 1) % modes.len())
        );
    }
}
