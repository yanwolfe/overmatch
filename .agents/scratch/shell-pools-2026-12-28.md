# Each shell in the rack has its own HP pool

The game's damage model, game state only. A design for #499, not built. It comes after the push law and the inside in battle (#556).

**After an independent reading** (`inside-build-order-2026-12-28.md`, which holds where they differ): the chain is built first, with 5 HP of heat a burst and without a thrown turret. The shares below are of hits that meet a shell. Counted over all rounds through the crew armour, a full rack is about twice as dangerous as today.

**In short.** A shell whose pool is emptied bursts by chance, about one in three, or is lost quietly. A burst is small: it takes the crew member beside it and the pools of the shells around it, and each of those takes its own chance. A full rack then mostly goes, the last quarter hardly ever does. Two laws are missing: the powder's burst and the pressure in the compartment.

**Reading the numbers.** MEASURED names its run. DERIVED is worked by hand from today's data. SIMULATED is a small script on the 92 and 55 real places (`tmp/art/reloading/chain/`, not in the repository): shells, crew boxes, engine, gearbox, breech and bulkhead, no other armour. It shows how chains behave; the game's own figures will differ. A tick is 1/32 s.

## 1. Today

1. The Tiger has four ammunition boxes, the T-34-85 three, 72 HP each (`tiger_1.tank.ron:302`, `t_34_85.tank.ron:248`). They stay full-size as the rack empties.
2. A round, a cone or a burst empties one. `process_cookoffs` (`src/damage.rs:872`) marks it `CookedOff` and drains every crew pool of the tank.
3. The crew rule (`knockout_from_counts`, 447) then knocks the tank out, with the cook-off as its cause.
4. `launch_turrets_on_cookoff` (915) throws the turret at 14 m/s, the same for every tank (`cookoff.ron`, two stand-ins, #394).
5. Everybody is told `NetTankStatus::CookedOff` and the turret's pose. The owner also gets each box's HP (`NetCrew`). The record names the box that decided it (`recorder.rs:443`).

**The game does not know which shell lies where.** Since #492 it knows how many lie in each group of places and how many of each kind are left (`ShellSupply`, `loading.rs:398`); kinds are one pool, by the owner's ruling. This adds the places and leaves the kinds a pool.

## 2. The law

**A. Places.** Every place is a volume from spawn, with its shape, its group and its turn to be emptied in the tank file. The tank holds a state for each: `Empty`, `Live`, `Burning { until, cause }`, `Spent`. It replaces `lying`; a group's count is a count of its live places. The armour set skips an empty place. Nothing is spawned or removed in play (ADR-0014).

**B. The pool.** A round, a cone or a burst doses a shell like any hard box. At zero, one chance decides, once: it burns and will burst, or it is spent.

- **Spent:** cannot be fired, stays in its place, still stops debris.
- **Burning:** after a delay it bursts, and its place is empty. A chain runs on in a tank already knocked out.

**C. The burst.** It throws one field from the middle of the shell, by the game's own field law: an even sphere (`FieldDescriptor::ball(0.0)`), which stays inside the tank's box as today's do. It doses crew, modules and shells; each shell reached takes its own chance. The chain is nothing more than that.

**D. What bursts is the powder, not the filler.** In our law a filler goes when an armed fuze sets it off, and a stowed shell's fuze is not armed. So every kind bursts alike (2.5, 2.85 and 2.48 kg of powder). Which kind lay there then does not matter: the shell lost is drawn from the kinds left, by their share.

**E. Who gets the credit.** A burning shell carries the round that emptied it, and a shell emptied by a burst takes over that burst's cause. The knockout goes to that round, seconds later if need be. Its reason stays `Cookoff` when a stowed shell's burst emptied the deciding crew pool.

**F. Shells on the way.**

| Where | Rule |
|---|---|
| Fired | Its place has been empty since the loader took it |
| In the breech, or in the loader's hands | No volume, so nothing can hit it: the game has no moving shape for it, and #556 left it out |
| Being carried forward to the ready rack | Still in its old place, as it is counted today, and can be hit there. If it is, the refill starts over with the next |

**The numbers.**

| Number | Start | Job | Where |
|---|---|---|---|
| A shell's pool | 10 HP, one for every tank and kind | `Unit`. An average line of the reference cone (12.5 HP) empties it, one at the rim (1.8) or a rifle bullet (at most 1.13) does not | `box_classes.ron`, beside `crew_hp` |
| The chance that it bursts | 0.3 | `Unit`: this is the balance. It stands where a law of how powder answers a blow would | `assets/damage/cookoff.ron` |
| Energy of its burst | 0.5 % of its powder's energy, 48 kJ | `StandIn` for missing law 1 | same |
| Delay | 0.15 to 0.45 s, drawn per shell | `StandIn` for how fast powder burns in an opened case | same |
| Pieces a case breaks into, one line each | 128 | `StandIn`: their number moves the result, see below | `spall_cone.ron` |
| Places: shape, group, turn | 92 and 55 | `Derived` from the drawings | tank file |

**The energy is the number that matters, not the chance.** A lone burst with nothing in its way, SIMULATED:

| Energy | Crew pools it empties, Tiger / T-34-85 |
|---|---|
| 25 kJ | 0.4 / 0.4 |
| 50 kJ | 1.1 / 1.0 |
| 100 kJ | 2.0 / 3.4 |
| 230 kJ | 4.0 / 4.9 |

At 230 kJ one shell knocks the tank out, which is today's shortcut again. At 50 kJ it takes the nearest crew member (knockout radius about 1 m, DERIVED), which is the owner's "just damage from it's own explosion". 50 kJ is also about what a case holds before it pushes its shell out: 34 bar in 3.65 l, 21 kN on the shell's base (DERIVED; the grip of the case mouth is ASSUMED).

The lines are part of this. At 230 kJ, 64 lines empty 2.4 Tiger pools, 256 lines 4.5 and 1,024 lines 4.0: with few lines the count decides the result. At 50 kJ it is 0.7, 1.0 and 1.1, so 128 is about enough for the crew. For a chain it is not a resolution: one line empties a shell, and 512 lines give 55 % where 128 give 70.

### Missing laws

1. **The powder's burst.** How much goes off at once follows from how long the case holds: pressure times volume at the moment it opens. The share above stands for it.
2. **Pressure in the fighting compartment.** The other 99.5 % burns too: 9.5 MJ a shell, about 2.4 bar in 10 m³ if none of it left (DERIVED, volume ASSUMED). That doses the crew, blows out through the hatches and lifts the turret: 0.4 bar on the ring carries 11 t (DERIVED). #394 waits for it.
3. **Fire (#526).** A spent shell and a burnt one leave nothing burning.

Law 2 is `compartment-gas-2026-12-28.md`. Of it, the chain needs one number, 5 HP a burst (`inside-build-order-2026-12-28.md`).

## 3. Worked cases

SIMULATED: a main-gun round is through the armour and meets at least one shell, half from the side, half from the front; 600 runs a row, chance 0.3. The last shells lie in the ready rack, where the loader keeps them.

| Load | A hit empties | No burst | Bursts, crew fights on | Knocked out | Bursts when any (middle / most) |
|---|---|---|---|---|---|
| Tiger, 92 shells | 5 | 24 % | 2 % | **73 %** | 27 / 41 |
| Tiger, 46 | 2 | 41 % | 25 % | **33 %** | 11 / 23 |
| Tiger, 23 | 2 | 44 % | 52 % | **3 %** | 7 / 15 |
| Tiger, 23 spread over all racks | 3 | 40 % | 13 % | **45 %** | 7 / 15 |
| T-34-85, 55 | 3 | 33 % | 7 % | **59 %** | 15 / 27 |
| T-34-85, 27 | 3 | 35 % | 17 % | **47 %** | 7 / 16 |
| T-34-85, 13 | 2 | 49 % | 31 % | **18 %** | 4 / 9 |

What we would find believable, and what absurd:

| Case | Believable | Absurd |
|---|---|---|
| Full rack, one hit | Knocked out in half to nine in ten, over one to three seconds | Never, or always |
| A quarter left | Now and then, up to one in three; often one crew member | As bad as full, or never a burst |
| Shells far apart | About as many bursts as when they lie together | A chain that crosses the engine bulkhead |
| A machine-gun bullet on a shell | Nothing; nine on the same shell empty its pool. It gets in only through an opening (#527) | One bullet, one tank |

- **Far apart does not exist inside a tank.** Spread as wide as the racks allow, 23 shells still stand 0.32 m from each other, and a burst empties a shell's pool out to about 1 m (DERIVED). They are worse than 23 in one rack, because they lie around the crew. The refill, which keeps the last shells in the ready rack, is the safe habit.
- **The outer rows shield.** A line stops at the first shell, so a burst deep in a stack reaches its neighbours, not the crew.
- **The chance moves the half-empty rack most.** Knocked out, Tiger, full, half, quarter: 50, 13 and 0 % at 0.2; 89, 70 and 25 % at 0.5.

## 4. What it costs

| What | Cost | Label |
|---|---|---|
| One burst, 128 lines | about 0.85 ms | DERIVED, between 0.50 ms at 64 and 1.47 at 256, MEASURED on the Mac in October |
| The longest chain above, all in one tick | 41 bursts, 35 ms of a 31 ms tick | DERIVED |
| The same with the drawn delay | one or two bursts a tick, 1 to 2 ms, for about 2 s | DERIVED |
| A round along the rows from side to side | up to 10 shells, each exit throwing a cone of its own: about 3.5 ms | DERIVED, 0.35 ms a cone |
| 92 more parts a tank | no physics; one more box test each when a round or a field is near the tank, and their transforms: 2,760 with 30 Tigers | not measured |

- **The cones of crossed shells cost and do nothing.** Each carries 15 HP over 32 lines, half an HP a line (DERIVED). If the measured price is too high, the answer is the law `spall_cone.ron` already names as missing, how much debris a material makes, never a rule for shells.
- **Each tank's chain is its own work,** since its bursts stay in its box: tanks run side by side. The draws come from the server's seed, the tank's life and the place, so the order of work changes nothing.

**To the clients.**

- Owner: two bits a place, 23 bytes for the Tiger, 14 for the T-34-85, when a place changes. The kinds left go as today. Shells stay out of `NetCrew`: 92 rows of about 4 bytes would go out with every change of any pool.
- Everybody: one message a burst, with the tank, the place and the tick, about 8 bytes. A long chain is 330 bytes over two seconds.
- The record: one row for each shell the round itself dosed, as for any component. It goes out at once; the recorder keeps it until the chain has ended, so that a knockout by the chain still finds its hit.

**The chain should be seen.** Four to seven rounds of bursts, 0.3 s each: one to two seconds of flashes at the hatches and a thump each, then perhaps the turret. The look and the sound are for `effects` and #231.

**To measure before it lands,** hosted: a round through a full rack, a chain with 30 tanks driving, and 30 tanks at rest with and without the places.

## 5. What goes

- `process_cookoffs`, `CookedOff`, the `cooked` argument of `knockout_from_counts`, `ammo: true` and its `hp`.
- The seven boxes in both tank files and both shape files; `ShellSupply::lying`, and each group's `count`, which is now the number of its places.
- Tests of the shortcut: `damage.rs` 1123 to 1194; `recording_tests.rs` 853 to 920, 1195 to 1255, 1726 to 1771, 1914 to 1929; `recorder.rs` 716 and 743. The launch tests (`damage.rs` 1508 to 1921) keep their mechanics and get the new trigger. The dev records s5 and s13 are recorded again.
- Prose: the glossary's **Cookoff**, the design doc's §§1, 1a and 8, the module doc of `damage.rs`.

**New tests, one invariant each:** an empty place meets no round; a shell takes its chance once; shells lying, in the gun and in the loader's hands add up to those left; a knockout by a chain goes to the round that began it.

**Order:** `inside-build-order-2026-12-28.md`.

## 6. For the owner

1. **How dangerous is a full rack?** Of the rounds that come through the crew armour, a rack loses the tank about one time in four today, whatever it still holds. Proposed: about one in two with a full rack, one in four (Tiger) or two in five (T-34-85) with half, one in seven with a quarter. It is one number, easy to move once felt.
2. **What does one shell do on its own?** Proposed: it puts the nearest crew member out of action, and the tank fights on. The other way, one shell is the end of the tank, and carrying less no longer helps.
3. **Are explosive shells more dangerous to carry than solid ones?** Proposed: no, every shell burns the same, so what you load is a choice about your targets. Yes would make the T-34-85, with 36 explosive shells of 50, clearly the worse tank to be hit in.
4. **Do you want to watch it happen?** Proposed: flashes at the hatches for a second or two, and only a big chain throws the turret. The other way is one bang, as today.
