# A dead tank stays for the whole match (2026-12-31)

Issue #631, the first half: how it stays, not how it looks. A paper on game state only, read against the code at 9fc9dd3c1; nothing was run.

**Labels.** MEASURED names its report. READ names file and line. DERIVED shows its working. ASSUMED has no source.

**The ruling.** It stays: no time limit, no removal when its player comes back, no cap on how many.

**How many.** Combat lasts 900 s and a respawn waits 10 s (READ, `assets/modes/battle.ron`). 30 tanks that live 60 to 120 s each leave 207 to 385 wrecks (DERIVED: 30 × 900 ÷ (life + 10); the lives are ASSUMED). Nobody can leave more than 90, so 30 tanks leave at most 2,700 and 61 at most 5,490 (DERIVED). The design is for 400 and must not break at 5,490.

## 1. The slots: one table that grows

**Decision.** Every shown tank keeps a slot, dead or alive. The tables behind the slots start at 128 and double when full. Nothing in them knows a wreck.

- **The name.** A part's 32-bit tag holds 24 bits of row, 2 of frame, 6 of slot (READ, `src/tank_slot.rs`). It becomes 16, 2 and 14: 16,384 slots and 65,536 rows. A kind has at most 239 drawn primitives (READ, the shipped `.glb` files); with a few far shapes each that is under 2,000 rows (DERIVED). `held` already refuses a row that does not fit.
- **What a slot costs on the graphics card:** 14.3 KB (DERIVED, sum of the first three rows).

| Table | A slot | At 64 today | At 512 |
|---|---|---|---|
| Marks (`tank_surface/hits.rs`): 1,024 cells × 8 B + 50 marks × 112 B | 13,792 B | 0.88 MB | 7.1 MB |
| Ground shade and dirt (`contact_shade.rs`): 16 records × 16 B | 256 B | 16 KB | 131 KB |
| Paint and number (`tank_surface/coat.rs`) | 224 B | 14 KB | 115 KB |
| Belts (`track/belt_draw.rs`), already a table that grows by pages | 3.2 KB | as needed | as needed |

- **The one part that cannot just grow** is the ground shade's grid: 128 × 128 cells, each a 64-bit mask with one bit a slot (READ, `contact_shade.rs:50-63`). Each cell becomes a start and a count into one list of slots. That is the same 8 bytes a cell, with no limit.
- **Growing** makes a new buffer, and Bevy then rebuilds every bind group that reads it (READ, `belt_draw.rs:32`). That is two doublings for 400 wrecks. Marks are rewritten from each tank's `HullMarks`, their only source.

**What lost**
- *A wreck's marks and dirt baked into a texture of its own.* A second way to draw a tank, for wrecks only; it breaks the shared material, and a wreck can still be hit.
- *Slots only for tanks near enough to see.* About 250 tags rewritten each time one comes into view, and marks that pop in.
- *A bigger fixed number.* 4,096 slots cost 58 MB from the first second (DERIVED) and still panic in the worst case.

## 2. The parting: the old tank lets go of its player

**Decision.** At the respawn the old root stays as it is. What a player's life puts on a tank becomes one bundle: the spawn inserts it, the parting removes it. The new life is a new tank, built at spawn from data as today (ADR-0014).

- **In the bundle:** `ControlledBy` with `ControlledSend`, `CombatantId`, `CombatantLife`, `RespawnState`, the bot's marks. The command goes to neutral and `CombatDisclosure` to hidden.
- **Why the identity must go.** A shot whose combatant has two live roots is held back, not drawn (READ, `src/net/client.rs:1733`). With two tanks of one combatant, no shot of a player who has respawned would be seen.
- **Why the command must be cleared.** Input is written only to tanks with `ControlledBy` (READ, `net/input_arrival.rs:491`), so the last command would hold for the whole match. A knocked-out tank can still have one crew member in action.
- **The number on the turret** is read from the combatant today (READ, `coat.rs:155`). It is paint on that tank, so it moves into `WornPaint`. Otherwise a late joiner sees the wreck without its number.
- **A player who leaves.** lightyear removes the tank with the link by default (READ, lightyear 0.31.0, `control.rs`). Decided: a tank still in action goes as today, a knocked-out one parts and stays.
- **Late joiners** get it with no new code: it is a replicated tank like any other.
- **Where the new tank stands.** Automatic placement looks only at tanks in action (READ, `net/server.rs:1041`) and bots return to their own spot unchecked. Both must use `resolve_free_spawn_xz`, which already counts every tank (`server.rs:780`).
- **On the client:** drop the game's own `Controlled` when the network's goes, or a player owns two tanks; nameplates skip knocked-out tanks.

**What lost**
- *Remove the old tank and spawn a wreck in its place.* It copies pose, marks, HP pools and the thrown turret into a second kind of thing; every client loads the scene again, and the sleep is lost.
- *A separate entity for the player, which owns a tank.* Cleaner, but every reader of the player's state on the tank changes. Worth it when a second reason comes.

## 3. At rest: almost nothing, after two repairs

Tanks already sleep, dead or alive, about 1 s after they stop (MEASURED, #512). Asleep, they are in no solve. Two things stand in the way.

**A tank knocked out on the move never sleeps** (READ, not run). Sleep needs both belts held by a brake (`track/transmission.rs:1825`, `track/sim.rs:506`). Only a driver sets the parking brake (`transmission.rs:2039`; a turn on the spot aside). With no driver in action, no brake holds and the sleep timer restarts every tick. An awake tank costs 0.119 to 0.166 ms a tick (DERIVED from hosted runs, `capacity-rerun-2026-12-02.md`, `-12-03.md`). 200 of them would cost 24 to 33 ms (DERIVED) against a bar of 18.75 ms.

*The missing truth, for any tank.* Friction that resists motion also holds at rest. Today the engine's drag stops only the crank's own spin (`transmission.rs:2127`) and rolling resistance fades to nothing at zero speed (`track/contact/forces.rs:161-175`). Both should hold up to their limit, and "held" should mean that something holds the belts, brake or not. On firm dirt, rolling resistance alone then holds a slope of 3.6° (DERIVED: arctan 0.062). On a steeper one the tank rolls down and rests at the bottom.

**A sleeping tank still works every tick.**

| Today, each tick | What changes it |
|---|---|
| A whole trial step of engine, clutch and brakes (`wake_driven_tanks`, `track/sim.rs`) | the command, the crew or a part, the load on the belts |
| Turret and gun drives (`tank/servo.rs:472`) | the aim, a part, the hull's motion |
| Repairs, crew, weapons, each part's state compared before sending | a hit, a command |

That is 30 to 50 µs a tank (DERIVED from the awake phases in `capacity-runs-2026-12-01.md`: driving 14, collider poses 10; the rest ASSUMED). 60 wrecks would be 2 to 3 ms and 400 would be 12 to 20.

*The law, for any tank.* A step that left its state unchanged, asked again with the same inputs, gives the same answer. So it is not asked until an input changes. A parked live tank saves the same. The target is under 5 µs a tank (ASSUMED until run): 0.3 ms at 60, 2 ms at 400.

**An engine** with no driver to serve it already runs down (READ, `transmission.rs:1110`). It idles on only where the driver is the one crew member left in action; that stays.

**What wakes it** is all there today: a push or falling piece through Avian's islands, a round's impulse, a support that goes (`contact.rs:528`). One known limit: a tank whose belts stand on another tank never sleeps. Wrecks make that commoner, so the runs count it.

**On the wire** a still tank sends nothing; components go out only when written.

## 4. A push

Masses are 57 t and 32 t, and each ground's grip is in `ground_types.ron` (READ). All forces are DERIVED, in kN. *Push* is the smaller of grip × weight and first-gear pull (694 and 187), less rolling resistance. *Shove* is what starts a wreck with locked tracks: grip × weight. *Swing* is what turns it by its end: 0.47 to 0.50 of that, for two tracks 3.6 to 3.7 m long pushed square 2.9 m from the middle. ASSUMED: a level push and even ground pressure.

| Ground | Tiger pushes | T-34-85: shove / swing | T-34-85 pushes | Tiger: shove / swing |
|---|---|---|---|---|
| Paving | 313 | 188 / 88 | 174 | 336 / 167 |
| Gravel | 369 | 224 / 104 | 171 | 398 / 198 |
| Firm dirt | 199 | 131 / 61 | 112 | 234 / 116 |
| Mud | 64 | 87 / 41 | 36 | 155 / 77 |

- **A Tiger shoves a T-34-85 aside** on everything but mud, on paving at up to 6 km/h (DERIVED: third gear's top speed; fourth is too weak). In mud it can only swing it.
- **A T-34-85 cannot shove a Tiger.** On paving it can just swing one by its end; on dirt it falls just short. Two together shove it on paving (348 against 336). Otherwise it stalls, which Yan has called fair.
- **A wreck whose brakes are off** rolls along its tracks for far less: about 22 kN for a Tiger on paving, plus its engine's drag.
- **A street** closed by a Tiger broadside is closed to a lone T-34-85 unless it can swing it or go through a wall. **A bridge** is the same sum, and what is pushed over the edge falls. Today's map has none.

No rule is needed. Walls and trees meet a wreck as they meet any body (`breaking-one-design-2026-12-30.md`, section 7).

## 5. What a client draws, and what a late joiner is sent

**Drawing is the real cost, not the server.** A Tiger is 253 drawn pieces and a T-34-85 199. 30 tanks took 14.0 ms a frame at LOW on an M4, against a goal of 8.3 (MEASURED, `codebase-patterns-2026-12-27.md`). Thirty wrecks in view beside thirty tanks could double that (DERIVED, if it grows in step). The answer is already designed there for all tanks: one mesh per moving part, which gives 90 and 70 pieces. A settled belt already writes nothing.

**A late joiner** is sent about 100 B a wreck, plus up to 50 marks of about 30 B (DERIVED from the component types; the mark's size is ASSUMED). That is at most 48 KB for 30 and 0.64 MB for 400, once. Building 400 tank scenes weighs more, and belongs in the loading screen. One flaw: dirt is worked out by each client as belts run, so a late joiner sees a wreck with the dirt it started with.

## 6. What to measure

Hosted, `scripts/aws/harness.py drive`, two cores (`c7a.large`), three trajectories each, 60 s read after 30 s of settling. Two tanks shuttle as in `e4-shuttle-2.json`; the rest stand 12 m apart on open ground. New: a workload event that empties the named tanks' crew pools through the ordinary dose path.

| Run | Beside the two shuttling tanks | Answers |
|---|---|---|
| A | nothing | the base |
| B | 30 parked, in action | a sleeping tank today |
| C, D | 30 and 60 knocked out while parked (58 before landing 2, for the 61-tank limit) | a wreck at rest |
| E | 30 knocked out at 15 km/h: 10 on the flat, 10 on 3°, 10 on 8° | how many sleep, and when |
| F | D, and a Tiger pushes one T-34-85 broadside on dirt for 30 s | only the pushed wreck wakes |
| G | D, and a client joins at 60 s | bytes and the longest tick |

Read the tick's mean and 99th percentile, tanks awake, `driving_us`, `servos_us`, `collider_poses_us`, `physics_step_us`, `publication_ecs_us` and bytes per link. Pass: D less A is under 0.3 ms, and F adds no more than two awake tanks, pusher and pushed, and their contacts. The hosted machines have no graphics card, so frame time with 30, 100 and 400 wrecks, and the frame in which a table doubles, need a real one.

**What would prove me wrong**
- E: tanks still awake on the flat after landing 1. Then the reading in section 3 is wrong or incomplete.
- D: over 5 µs a wreck after landing 4. Something still walks every part.
- A visible hitch when a table doubles. Then size it while the match loads, from seats and match length.
- `ControlledSend` left without its filter tells every client the tank is theirs. This was read, not run: landing 3 tests it with two clients.

## 7. Landings, in order

| | What | Deletes | Seen in play |
|---|---|---|---|
| 1 | Friction holds at rest, for the crank and for rolling | the crank-only stop in `free_crank_impulse`; "only a brake holds" | a tank knocked out on the move rolls out and stays put |
| 2 | Tables that grow: tag 16/2/14, the shade's lists, doubling | the 61-tank limit and its panic, the 64-bit masks, `assert!(SLOTS == 64)` | nothing |
| 3 | The parting, the painted number, spawns clear of every tank | the despawns at the respawn (`server.rs:1193`, `1693-1694`); the number read from the combatant | your old tank stands where you lost it, and late joiners see it |
| 4 | A resting tank is asked only when an input changes | the trial step and drive work each tick for a settled tank | nothing; the server has room |
| 5 | The runs of section 6 | – | – |
| 6 | One mesh per moving part, all tanks | about two thirds of the drawn pieces | steadier frames in a crowded valley |

1 and 2 come before 3: without them the first long match fills the server's tick and then stops the client. Belts resting on another tank become a landing only if the runs show they matter.

**For Yan:** nothing blocks. Two choices are made here and easy to turn: a player who leaves takes a tank still in action with them, and a wreck keeps its number but shows no name.
