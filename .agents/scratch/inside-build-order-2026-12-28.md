# Build order: shells, gas, fire, thin walls

The game's damage model, game state only. On paper, nothing built. Rewritten after an independent reader went over it and the four papers of 28 December (`shell-pools`, `compartment-gas`, `fire`, `thin-walls`). Where a paper and this page differ, this page holds.

## 1. Steps

Each lands alone, and nothing in it is written to be thrown away.

| | Step | What a player notices | What goes | Waits for |
|---|---|---|---|---|
| 1 | **Shells.** A place, a pool and a chance for each; the chain of bursts; 5 HP of heat a burst to every crew pool | Shells burst one after another. A small load is a smaller danger. The turret no longer flies off | The seven boxes, `lying`, each group's `count`, `process_cookoffs`, `CookedOff`, launch speeds and detachment | The owner's answer |
| 2 | **Lids** fly open when the powder burnt in a compartment, over its volume, passes their hold | Flame stands in the hatches | Nothing | Openings and lids of #556 |
| 3 | **Own weight.** Inertia by a material's own density, in full; the thin-plate share on strength alone | Rounds leave brick and clay slower | Inertia scaled by strength and by the share | The push law: same walls |
| 4 | **Thin parts.** Debris with a size, the fuze by speed lost, fuel tanks and radiators as hollow parts | A full front tank shields the T-34-85's crew | "The first hard body stops it" | 3 |
| 5 | **Fire,** the key, the extinguisher | Flames, and some seconds to act | "An engine may ignite" (design § 8) | 2, 4 |
| 6 | **The turret, minutes later** | A wreck loses its turret | Nothing | Wrecks that stay: today one goes when its player returns, after 10 s or more |

## 2. How dangerous step 1 is

SIMULATED: rounds already through the crew armour, half from the side, half from the front. Share that loses the tank by its rack (today 2,000 lines a load, three points either way; step 1 counted directly over 6,000 rounds a load, about one point):

| | Today, any load | Full | Half | Quarter |
|---|---|---|---|---|
| Tiger | 25 % | 49 % | 27 % | 13 % |
| T-34-85 | 29 % | 48 % | 36 % | 17 % |

**A full rack is about twice as dangerous as today, a quarter load about half as dangerous.** The papers gave shares of the hits that meet a shell, which reads milder: far more rounds empty a shell of 10 HP than a box of 72. If that is too much, the chance of 0.3 is the number to move.

## 3. What the reader overturned

- **Shells before gas is possible.** Bursts alone knock out 65, 27 and 6 % of the Tiger's hits on shells (full, half, quarter) and 60, 46 and 14 % of the T-34-85's. Only the thrown turret is lost, and the gas law removes that anyway.
- **The gas law shrinks to one number.** 5 HP a burst gives the same result as the full simulation on 91 to 99.8 % of hits. Pressure stays only as step 2's sum.
- **The turret after minutes is hardly ever seen,** see step 6.
- **The 128 lines are no resolution.** One line empties a shell, so their number moves the result: 512 give 55 % where 128 give 70. They are the pieces a case breaks into, 128 of 2.7 g at 530 m/s (DERIVED from 48 kJ), a `StandIn`.
- **The fuze rule was wrong.** The source restarts the delay on a later plate and names no thickness. Today's rule stays until step 4.
- **Thin walls did not use the game's law.** `ResistanceCharge` scales the whole force, inertia too, so 1.5 mm costs the 88 mm round 0.9 kJ. The disc it cuts out carries 21 kJ at that speed (DERIVED). With the share on strength alone it is 13, and the speed a plate just stops moves by 2 % at most: the fit stands, since at those speeds inertia hardly counts.

## 4. One rule for each question

| Question | Rule |
|---|---|
| What arms a fuze, what restarts it | One measure, the speed lost across a body, with two thresholds: about 70 m/s arms (35 mm of armour at 770 m/s), about 7 restarts (DERIVED from an ASSUMED spring stroke; 3 to 16 possible). Sheet does neither. A stowed shell, at 81, does both |
| What matter is | A density and a resistance; the resistance may be nothing, both may not. So fuel is ordinary matter. A witness stays what ADR-0040 says: it is defined by how it is dosed. `park/rest-lodges` refuses a resistance of nothing: step 4 relaxes that |
| Who empties a crew pool | Bursts by the field law; powder and fuel by heat. `knockout_from_counts` only counts |
| Who gets the credit | The round that opened the first source still burning. `Cookoff` for powder, a new reason for fuel |
| Fire in a shut tank, and in an open one | A flash of about 11 HP, then out; 1 HP a second until put out |
| Heat into shells | None. One threshold for all would open every shell at once |
| A part that is not there: empty place, open lid, drained tank | One state a part, in `armour_set.rs`, built in step 1 |

## 5. Before a builder starts

**Step 1** (worked out in `single-shells-list-2026-12-28.md`)

- `throw_burst` needs a round in flight and its tally. A shell's burst has neither: the throw must stand on its own first.
- A record closes when its round ends (`recorder.rs`). Bursts come up to some seconds later, so the credit needs an owner that outlives the round.
- Files: both tank files and shapes, `loading.rs`, `armour_set.rs`, `damage.rs`, `ballistics.rs`, `recorder.rs`, `protocol.rs`, `cookoff.ron`.
- Price: 1 to 2 ms a tick for about 2 s a chain (DERIVED); 92 more parts a tank, not measured. `park/round-cost` removes the clocks inside a throw, so read the march as a whole and its counts.

**Later steps**

- `Ammunition` and `EngineBlock` have no density, and the 200 of `Ammunition` has no derivation.
- A fuel tank has no HP pool yet; its sheet is known for the Tiger's lower tanks alone.
- The Tiger's turret floor waits for a drawing with its thickness.

**Not checked:** the odds with fire added; the outside sources, read by one of us only.
