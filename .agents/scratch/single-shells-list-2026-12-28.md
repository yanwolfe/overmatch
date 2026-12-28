# Single shells: the builder's list

**Decided by the owner on 29 December: there is no chain.** "once one shell has exploded, it's basically over"; countermeasures such as wet stowage or fireproof bins "limit the risk of explosion of each shell", and fewer shells aboard are fewer that can be hit. The law is now:

- A stowed shell whose pool is emptied takes one chance. It bursts, and the tank is knocked out by its rack at once; or it is spent, cannot be fired, and stays in its place.
- The chance is a `Unit` and starts at 0.1. A tank whose racks were wet or stood in bins carries that as a fact of its data, and the fact lowers the chance; neither tank of today had it.
- What goes from this list: the bursts without a round (§ 1), `Burning` and the due ticks, the chain's cause (§ 3, the round that emptied the shell decides), the 5 HP a burst, the message to everybody. What stays: the places, the pool, `Spent`, the seed's own module, the counts, the turret staying on.
- The shells left in a lost tank burning off one after another are a picture, by their number, and belong to how a wreck looks.

SIMULATED, 6,000 rounds a load through the crew armour (`one-is-over.mjs`, not in the repository), share that loses the tank by its rack:

| Chance a shell | Tiger full / half / quarter | T-34-85 full / half / quarter |
|---|---|---|
| 0.05 | 15 / 9 / 4 % | 15 / 10 / 6 % |
| **0.1** | **26 / 16 / 8 %** | **26 / 19 / 11 %** |
| 0.3 | 51 / 34 / 19 % | 53 / 43 / 25 % |
| The chain at 0.3 | 49 / 27 / 13 % | 48 / 36 / 17 % |
| Today, any load | 25 % | 29 % |

The chain changed little about who is lost; it moved the middle and low loads by 6 to 8 points. What is lost with it is a shell that puts one crew member out of action while the tank fights on. Fire (#526) can give such a middle later. Sections 1 to 6 are to be rewritten to this before the building starts.

The game's damage model, game state only. Step 1 of `inside-build-order-2026-12-28.md`, for the lane that builds it. Nothing starts before the owner has answered how dangerous a full rack may be. READ against `main` at ffd3a11d6, `park/rest-lodges` (34d617a9b) and `park/round-cost` (7270250d5); nothing here has been compiled. The law and its numbers are in `shell-pools-2026-12-28.md` § 2; where the two differ, this page holds.

**Land both parks first.** Neither changes what is below, but `round-cost` edits `walk_field` and raises `PROTOCOL_REV` to 125.

## 1. A burst without a round

- `walk_field` (`ballistics.rs`) needs no round already: a `FieldThrow`, a spread, a tally. `throw_burst` stays the round's. The shell's burst is a second caller, `burst_shells`, a system after the march and before `DamageConsequences`.
- The throw: origin the middle of the place, any axis, `FieldDescriptor::ball(0.0)` in 128 directions of its own, strength `field_strength(48 kJ)`, the burst's unit, `inside` the tank's box. The place turns `Empty` before the throw, so its own shell is not in the way.
- Poses: the end of the tick. That is what the world reads with no moment set, as the march leaves it.
- The tally is a fresh `ShotDose` for each burst, a plain value, settled at once; then 5 HP from every crew pool of the tank. No armour mark, no `ShellMarched`: a burst inside a tank's box loads no construction (`breakage.rs`, `read_shell`).
- Order within a tick: by due tick, then place. The delay is at least one tick, refused at load otherwise, so a tick never feeds itself.
- **Side by side by tank.** A burst reads and doses its own tank alone. What prevents it today is `ProjectileMarchWorld`: three `Cell`s (`moment`, `sweep`, `contact_motion`, about 30 uses) make it unfit to share. They are the march's scratch; move them to the march. Pools and events commit in tank order.

## 2. The state

| What | Where | Who sees it |
|---|---|---|
| Each place: `Empty`, `Live`, `Burning`, `Spent` | `ShellSupply`, in place of `lying` | The owner |
| Due ticks, and the round that began the chain | One component on the tank, from spawn | The server |
| A shell's HP pool | `ComponentHealth` on the place's volume | The server |
| "Not there" | One flag a part in `ArmourSet`, set where a place changes | Every reader of the set |

- `Ammo` becomes the marker that names its place. `health_bearing_volumes` leaves those volumes out, so `NetCrew` keeps its rows and its order.
- A lost shell's kind is drawn from the kinds left without the one in the gun or in hand, whose kind is known. Then `pass_over_what_ran_out`. A refill whose shell is hit starts over with the next.
- `put_back` keeps its promise of room: a spent shell stays in its own place.
- **One seed, one owner.** The chance must not follow from what a player can know. One such seed exists: `SpawnPlacement` takes it from the system's own randomness at server start and never sends it, for the one thing the server draws today, where a tank appears on an empty field. It moves out into a module of its own beside the simulation (offline play and the sandbox have shells but no net server), and both users ask there. A shell's draw is a hash of the seed, the tank's life and the place, not the next number of a stream: a stream would depend on the order in which tanks are worked.

## 3. Who gets the credit

- **One cause a tank, not one a shell:** the round that lit the first shell while nothing burned. It is cleared when nothing burns. It holds the `ShotId` and the encounter, both plain values, so the round may be long gone.
- **The deciding pool names both, reason and round.** Today `mark_dead_tanks` picks the reason and `attribute_kills` the round, each by its own search. Instead every emptied pool goes into one log of the tick, in order, with what emptied it (a round, or a burst with the chain's cause). `knockout_from_counts` finds the emptying that left fewer than two crew members in action; reason, round and `TankKnockout` come from it.
- **A record no longer says who was knocked out.** It goes out when its round ends, as now; a chain decides 0.7 s later or more. Waiting would hold up the shooter's picture of every hit on a shell. So `killed` and `Audience::KilledVictim` leave the record, and the knockout names its record (§ 5). The kill cam is their only reader, and it already takes the two in either order.

## 4. What goes

| Goes | With it |
|---|---|
| `process_cookoffs`, `CookedOff`, `ammo: true` with its `hp`, the seven boxes in both tank files and shapes, each group's `count` | The cook-off rows of `the_crew_rule_decides_every_knockout`; in `recording_tests.rs` the second half of `the_killing_shot_alone_is_attributed`, `a_later_cookoff_on_a_crew_loss_husk…`, the last part of `a_round_that_strikes_a_tank_again…` and of `an_emptying_is_timed…`. Records s5 and s13 are made again |
| `launch_turrets_on_cookoff`, `LaunchedTurret`, `TurretDetached`, `LaunchedTurretPose`, `cookoff.ron`'s two speeds, `armour_set::rebase`, `tank/integrity.rs`, the turret's fate in the score line, the branches in `aim`, `camera`, `sfx/turret`, `tank/view`, `sandbox`, `net/rig`, `net/server` | Their tests: four in `damage.rs` (1500, 1776, 1803, 1918), and those in `integrity.rs`, `tank/view.rs`, `net/protocol.rs` (1050), `recorder.rs` (`an_open_encounter_keeps_its_pose…`). `collider_rehome` stays: debris uses it |

**What must hold instead,** one test each, with the mutant it catches:

1. An empty place meets no round and no line; a spent one stops both. (Reading the pool, not the state.)
2. Whatever is played and hit, shells lying ready, in the gun and in hand add up to those left, and each is fired, lost or left once. (`every_shell_is_fired_once…`, with hits added.)
3. A shell takes its chance once and bursts at most once, never in the tick that emptied it.
4. A knockout by a chain goes to the round that began it, though it has ended and a second round has hit since; once nothing burns, the next hit begins its own.
5. A round that empties the deciding crew pool while shells burn is named with its own reason, crew loss.
6. The kill cam plays the named record when the name comes after it.
7. An observer is sent no place.

## 5. The wire

Sizes are DERIVED from the fields, not measured.

| To | What | Size |
|---|---|---|
| Owner | The places, two bits each, inside `WeaponGate`, which `admit` checks as one | 23 bytes Tiger, 14 T-34-85, with every change of the gate |
| Everybody | A burst: tank and tick, **not the place**. The paper sent it, but ammunition is the owner's alone (`disclosure.rs`). The view puts the flash at the hatches | about 7 bytes |
| Struck player | A knockout's record: life, shot, encounter | about 20 bytes, once a life |
| Both | The record: a row for each shell the round itself dosed, not for all 92 | as any component |

`NetTankStatus` stays as it is. `PROTOCOL_REV`: the next free number at the landing, and the wire pins of `net::protocol`.

## 6. Order and price

1. **First, alone, nothing changes in play:** the cells out of the shared world, the tick's log of emptied pools (today's shortcut writes what it empties into it, with its round), the knockout that names its record.
2. **Then in one landing:** places, chain, wire, the seed's own module with its second user, and all of § 4. Boxes and places side by side would be two models of one rack.

MEASURE hosted, in this order: a burst in a Tiger with its 92 more parts (the 0.85 ms is DERIVED from tanks without them, and each line now has more to test); 30 tanks at rest with the places; the worst tick of the longest chain. If a burst is too dear, look at the parts a line tests, not at the 128: their number moves the result.
