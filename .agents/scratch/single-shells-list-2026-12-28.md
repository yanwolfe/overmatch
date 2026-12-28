# Single shells: the builder's list

The game's damage model, game state only. One landing, after #614. READ against `main` at bf79bf522; nothing here has been compiled.

**Decided by the owner on 29 December: there is no chain.** "once one shell has exploded, it's basically over"; countermeasures such as wet stowage or fireproof bins "limit the risk of explosion of each shell", and fewer shells aboard are fewer that can be hit.

## 1. The law

- Every place for a shell is a volume. While a shell lies there it stops rounds and debris and has an HP pool of its own.
- When a round empties that pool, the shell is lost and its place is empty from the end of the tick. It takes one chance: it bursts, and the tank is knocked out by its rack in that tick, or it is just gone. A lost shell that stayed as a dead weight in its place would need a third state, block the place and hold up debris; no player could tell the difference.
- The shell in the gun and the one in the loader's hands have no volume and cannot be hit, as today.

| Number | Start | Job | Where |
|---|---|---|---|
| A shell's pool | 10 HP, every tank and kind | `Unit` | `box_classes.ron`, beside `crew_hp` |
| The chance that it bursts | 0.1 | `Unit`: the balance | `cookoff.ron` |
| Places: shape, group, turn to be emptied | 92 Tiger, 55 T-34-85 | `Derived` from the drawings (`racks.json`, not in the repository) | Tank file; a group's `count` is then the number of its places |

A tank with wet racks or bins will state that at its places, and it lowers the chance. Neither tank had them, so the field comes with the first that did.

SIMULATED on the real places: rounds through the crew armour, half from the side, half from the front; share that loses the tank by its rack.

| | Today, any load | Full / half / quarter at 0.1 |
|---|---|---|
| Solid round, Tiger | 25 % | 26 / 16 / 8 % |
| Solid round, T-34-85 | 29 % | 26 / 19 / 11 % |
| Round that bursts inside, Tiger | 69 to 77 % | 46 to 50 / 26 to 31 / 15 to 17 % |
| Round that bursts inside, T-34-85 | 70 to 86 % | 41 to 52 / 30 to 37 / 15 to 17 % |

The ranges are two speeds behind the plate, 450 and 600 m/s (ASSUMED). At 0.2 a full rack costs about 42 % with a solid round, at 0.3 about 52 %. The number of lines in a debris cone, 16 to 128, moves a full rack between 17 and 26 %.

## 2. The state

- **`ShellSupply` holds one bit a place,** in place of `lying`: a shell lies there or not. A group's count is a count of its places, so nothing is stored twice. Loading takes from a group in its turn; a shell put back or carried forward goes to the free place whose turn is last.
- **The pool** is `ComponentHealth` on the place's volume, from spawn. It belongs to the shell: laying one in a place fills it.
- **"Not there"** is one flag a part in `ArmourSet`, written where a place changes, so every reader of the set skips an empty place. Nothing is spawned or removed in play (ADR-0014).
- **`Ammo` names its place.** `health_bearing_volumes` leaves these volumes out: 92 rows would go out with every change of any pool. The owner's X-ray then reads the places, not `NetCrew`.
- **`ShellSupply::lose(place)`** clears the bit and takes one shell off `left`. Its kind is drawn from the kinds left by their share, without the shell in the gun or in hand, whose kind is known. Then `pass_over_what_ran_out`. A refill that has nothing left to carry ends: today `refilled` returns early there, and the loader would seem to carry until the next shot.

## 3. What stays, what changes

`process_cookoffs` stays, with a new head. For each place whose pool was emptied, by tank and place: `lose` it, then draw. A shell that bursts gets `CookedOff` and joins `cooked`. From there the system stays word for word, and its credit comes out right: `volumes` holds only shells that burst, so it finds the round that emptied the first of them. It must not scan 92 places a tank each tick; `Changed<ComponentHealth>` is enough.

| Stays as it is | Changes |
|---|---|
| `kill_crew`, `mark_dead_tanks`, `announce_knockouts`, the log and the named record of the ground work | `record.rs`: an emptied shell reads `Cookoff` only where `CookedOff` stands, else `Lost`. Records close after the consequences, so it stands by then |
| `KnockoutReason::Cookoff`, `NetTankStatus`, the kill cam | `ShellSupply::admit`: the places are as many as the tank's; the sum holds as before |
| `launch_turrets_on_cookoff` and all that follows a launch: it hangs on `CookedOff`. Whether a turret flies is a question of how a lost tank looks, and that has its own thread | Glossary, **Cookoff**: a stowed shell bursts, no longer an emptied volume |

**What goes:** the seven boxes in both tank files and shapes, `ammo: true` with its `hp`, each group's `count`, `lying`. Dev records s5 and s13 are made again.

**The draw needs no module for the seed.** One resource beside `process_cookoffs`, with its own start from the system's randomness, never sent. A stream is enough: the system is serial and draws in order of tank and place. What it shares with `SpawnPlacement` is the generator, some ten lines of SplitMix64, and those move to one home. A test sets the chance to 0 or 1, not the seed.

## 4. What must hold

One test each, with the mutant it catches.

1. An empty place meets no round and no line. (A reader of the set that skips the flag.)
2. Whatever is played and hit, shells lying ready, in the gun and in hand add up to those left, and each is fired, lost or left once. (`every_shell_is_fired_once…`, with hits.)
3. At chance 1 an emptied shell knocks the tank out, and the knockout names the round that emptied it. At chance 0 the tank fights on with one shell fewer. (`the_crew_rule_decides_every_knockout`, its cook-off rows.)
4. A round that empties the crew's pools and a shell that does not burst is crew loss, and its record says `Lost`. (Every emptied shell read as a cook-off.)
5. A shell laid where another was reduced has a full pool.
6. A refill whose last shell is lost ends, and the loader rests.

## 5. The wire

The places go to the owner alone, one bit each, inside `WeaponGate`: 12 bytes for the Tiger, 7 for the T-34-85 (DERIVED). No new message. `PROTOCOL_REV`: the next free number at the landing, and the pins of `net::protocol`.

## 6. To measure, hosted, once

- 30 tanks at rest, before and after: 92 more parts a tank.
- A round through a full rack: up to 10 shells in a row, each exit with a cone of its own, about 3.5 ms (DERIVED, 0.35 ms a cone). If that is too much, the answer is how much debris a material makes, never a rule for shells.
- The table above in the game's own march, before the chance is judged in play.
