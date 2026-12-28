# Build order: shells, gas, fire, thin walls

The game's damage model, game state only. On paper, nothing built. Rewritten after an independent reader went over it and the four papers of 28 December (`shell-pools`, `compartment-gas`, `fire`, `thin-walls`). Where a paper and this page differ, this page holds.

## 1. Steps

Each lands alone, and nothing in it is written to be thrown away.

| | Step | What a player notices | What goes | Waits for |
|---|---|---|---|---|
| 1 | **Shells.** A place, a pool and a chance for each; one that bursts ends the tank (`single-shells-list-2026-12-28.md`) | A small load is a smaller danger; a shell that is hit is gone | The seven boxes, `lying`, each group's `count` | #614 |
| 2 | **Lids** fly open when the powder burnt in a compartment, over its volume, passes their hold | Flame stands in the hatches | Nothing | Openings and lids of #556 |
| 3 | **Own weight.** Inertia by a material's own density, in full; the thin-plate share on strength alone | Rounds leave brick and clay slower | Inertia scaled by strength and by the share | The push law: same walls |
| 4 | **Thin parts.** Debris with a size, the fuze by speed lost, fuel tanks and radiators as hollow parts | A full front tank shields the T-34-85's crew | "The first hard body stops it" | 3 |
| 5 | **Fire,** the key, the extinguisher | Flames, and some seconds to act | "An engine may ignite" (design § 8) | 2, 4 |
| 6 | **The turret, minutes later** | A wreck loses its turret | Nothing | Wrecks that stay: today one goes when its player returns, after 10 s or more |

Steps 2 and 6 were fed by the chain, which the owner dropped on 29 December. They now belong to how a lost tank looks, by its cause and the shells left in it, a thread of its own.

## 2. How dangerous step 1 is

The table stands in `single-shells-list-2026-12-28.md`.

## 3. What the reader overturned

- **The turret after minutes is hardly ever seen,** see step 6.
- **The fuze rule was wrong.** The source restarts the delay on a later plate and names no thickness. Today's rule stays until step 4.
- **Thin walls did not use the game's law.** `ResistanceCharge` scales the whole force, inertia too, so 1.5 mm costs the 88 mm round 0.9 kJ. The disc it cuts out carries 21 kJ at that speed (DERIVED). With the share on strength alone it is 13, and the speed a plate just stops moves by 2 % at most: the fit stands, since at those speeds inertia hardly counts.

## 4. One rule for each question

| Question | Rule |
|---|---|
| What arms a fuze, what restarts it | One measure, the speed lost across a body, with two thresholds: about 70 m/s arms (35 mm of armour at 770 m/s), about 7 restarts (DERIVED from an ASSUMED spring stroke; 3 to 16 possible). Sheet does neither. A stowed shell, at 81, does both |
| What matter is | A density and a resistance; the resistance may be nothing, both may not. So fuel is ordinary matter. A witness stays what ADR-0040 says: it is defined by how it is dosed. `park/rest-lodges` refuses a resistance of nothing: step 4 relaxes that |
| Who empties a crew pool | Bursts by the field law; fuel by heat; a stowed shell that bursts empties all of them |
| Who gets the credit | `Cookoff`: the round that emptied the shell. A new reason for fuel: the round that opened the first source still burning |
| Fire in a shut tank, and in an open one | A flash of about 11 HP, then out; 1 HP a second until put out |
| Heat into shells | None. One threshold for all would open every shell at once |
| A part that is not there: empty place, open lid, drained tank | One state a part, in `armour_set.rs`, built in step 1 |

## 5. Before a builder starts

**Step 1:** `single-shells-list-2026-12-28.md`.

**Later steps**

- `Ammunition` and `EngineBlock` have no density, and the 200 of `Ammunition` has no derivation.
- A fuel tank has no HP pool yet; its sheet is known for the Tiger's lower tanks alone.
- The Tiger's turret floor waits for a drawing with its thickness.

**Not checked:** the odds with fire added; the outside sources, read by one of us only.
