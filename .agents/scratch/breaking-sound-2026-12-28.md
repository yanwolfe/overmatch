# The sound of things breaking: what the game already knows, and what it costs (on paper, 2026-12-28)

The game's buildings and trees, view only. Nothing here is built; it waits for the owner's answer on the page (`tmp/art/sound/break/index.html`, not in git; its law: `LAW.md` beside it). MEASURED means counted on that page's recorded drives unless it says otherwise. No code was timed.

**Answer.**
1. **Nothing has to be sent.** Every row of the law follows from what a player's machine already gets.
2. The energy a round leaves in a wall is already in the hole the server sends.
3. Five houses falling at once are a small job for the machine, and never more than 16 sounds.
4. The page has six stand-ins, not the three I named in my report. Five can go; one stays, with its missing law named.

## 1. What the player's machine knows

| Row | Known today | Missing |
|---|---|---|
| **Joint opened** | Which joint, and when it is shown: `BreakShown` (`construction/view/crumbs.rs:72`), written by `present_record` (`view.rs:942`). Its area, place and direction: `Joint` (`fracture.rs:510`). J/m² across and along the grain: `Seam`, `Joint::planes` | Whether it only cracked or parted. The record says so (`Event::Crack`, `Separate`); `BreakShown` drops it. One field, local |
| **Piece struck or landing** | Its pose for every tick it moves, exact floats: `DebrisPose` (`net/debris_stress.rs:97`), its chunks (`Piece`, `breakage.rs:1296`), so its mass. A step in its speed is the blow. On what: the terrain and its ground (`GroundField::weights_at`), drawn pieces (`DrawnPieces::near`, `view.rs:1314`), the hull | The contact itself; it is read from the step and the nearest surface. One seam: `net` hands the sound each piece's speeds by tick, so that the sound never reads the network's history itself |
| **Tank slowed** | Its speed, in steps of 1/256 m/s (`protocol.rs:951`, `wire_quant.rs:199`): at most 0.6 kJ wrong at 5.4 m/s (DERIVED). Its mass: the tank sheet | Why it slowed. Full braking takes up to 83 kJ a tick at that speed (DERIVED, 0.9 g), as much as a wall. So it counts only while the hull touches a building or a piece |
| **Piece pushed** | Weight x the row's friction x its speed over the ground | What the hull squeezes on top. The engine's power (`EngineRun` and the sheet) is the ceiling |
| **Chunk crushed** | Which, where and how it lay: `Broke::Chunk`. The work that opens all its bricks: `Sections::work` (`fracture/sections.rs:242`) | Nothing. The page uses a drop of 0.6 m instead |
| **Small rubble** | Each drawn brick's real landing: `crumbs/motion.rs` | Nothing |

**If contacts were sent instead:** about 10 bytes each (ESTIMATE), 1,397 for the village house (MEASURED), so 14 kB a house to every player, or 1 kB once grouped. The poses it would repeat are 134 kB already (4,784 x 28 bytes, DERIVED, without headers). Rejected.

## 2. Where the grouping sits, and what five houses cost

In a new `src/sfx/breaking.rs`, once a tick, after `present_record`:

1. blows and opened joints of the tick;
2. **55 ms and 3 m** make one sound. That is two ticks. The next tick's poses are already here, since drawing between two ticks needs both, so nothing is delayed;
3. a blow, or only the grinding between two blows;
4. **20 dB**, judged at the ear and over all sites together. The page judges one site;
5. **16 voices**, one pool beside the others (`sfx/graph.rs`), which has room: 268 of the 528 voices its bound allows (DERIVED).

**All five houses in the same second**, five times the worst tick of one:

| Input | One village house (MEASURED) | Five |
|---|---|---|
| Pieces moving at once | 36 | 180 |
| Contacts in a tick, in two | 23, 44 | 115, 220 |
| Record entries in a tick | 88 | 440 |

| Work in that tick | Operations | At 1 ns each |
|---|---|---|
| Speed steps | 180 x 30 | 0.01 ms |
| What each contact struck | 115 x 24 points x 30 | 0.08 ms |
| Grouping, 40 groups open | (220 + 440) x 40 x 5 | 0.13 ms |

**ESTIMATE: about 0.2 ms, in one tick**, against 8.3 ms for a picture at 120 a second. The weak inputs are 40 open groups and 1 ns.

**On the sound's own thread:** `Round`'s 64 voices take about 6 % of a block (`sound.md`: 11 % less 5 %, MEASURED hosted), so 16 take 1.5 %. Grinding, debris and crown are beds, for the four nearest sites, at a running gear's cost (8 take 5 to 6 %): 3 %. Together under 5 % (DERIVED), however many houses fall.

## 3. What a round leaves in a wall, and what I need from #602

`holes_of` (`breakage.rs:2528`) makes a hole's volume from the energy over the row's crush energy. Read backwards, the hole gives the energy: volume = the larger of π r² L and 4/3 π r³, with L the way inside the chunk, cut at its faces because `open_ends` moves the ends out.

Check, 88 mm solid through one brick wall: the hole gives 277 kJ, the speeds before and after (770 and 734 m/s, 10.2 kg) give 276 kJ (DERIVED; radius and speeds from the shells paper). A radius sent in whole millimetres is wrong by 2 % at most here.

Needed, so that it comes out of that work:
- **The front radius keeps meaning energy.** The back opening travels as its own radius and speed, as section 5 of that paper plans. If both became one number, the energy could no longer be read.
- **The back's radius and speed give the thrown mass and its flight** by the same formula the drawn bricks use, so sound and picture land together.
- **`Dust` carries its launch speed**, as planned.
- **The hole, the dust and the round's impact name the same tick.**
- A round that passes an opening writes no hole, so it makes no sound. That follows by itself.

## 4. Sheet iron

**My recommendation: no row now.** The houses design makes tin a coat on boards (its section 1). The sound can read the coat's name as the view does: a board that wears tin lands as wood, with a sheet's sound for 5.1 kg/m² over it. That weight is one fact and needs one home, beside the tin look.

If a roof ever stands as sheet on open battens, the row is that layer, 50 mm thick, as the thatch row is planned:

| Fact | Value | Label and source |
|---|---|---|
| Density, kg/m³ | 292 | Derived: 510 kg of sheet and 2.12 m³ of boards and battens for 100 m² (READ, [roofing process chart](https://www.opengost.ru/iso/18558-tipovaya-tehnologicheskaya-karta-na-ustroystvo-i-remont-metallicheskoy-krovli.html), table 5; a later Soviet or Russian text, not of 1944), wood at the Wood row's 448 |
| Steel's share of the section | 1.3 % | Derived: 5.1 kg/m² over 50 mm. The chart gives sheets of 0.4 to 0.8 mm |
| Pull, Pa | 5.8e6 | Derived: that share of 445 MPa (Rm in the MildSteel row). A folded seam opens sooner: Unknown |
| Opening work, J/m² | 2,600 | Derived: the share of 200 kJ/m². Mild sheet reads 130 to 275 ([IF steel, 1 mm](https://www.academia.edu/116522674/Fracture_toughness_evaluation_of_interstitial_free_steel_sheet_using_Essential_Work_of_Fracture_EWF_method), [ST37-2](https://www.researchgate.net/publication/281108960_Tenacity_of_Sheet_Steel_ST37-2_by_the_Essential_Work_of_Fracture_Method), [strain-aged](https://research.polyu.edu.hk/en/publications/the-essential-work-of-plane-stress-ductile-fracture-of-a-strain-a/)); CLAIMED, search extracts only |
| Shear, Pa; sliding work, J/m² | 3.3e6; 2,600 | Derived: pull over √3. Unknown: held at the opening work |
| Stiffness E, G, Pa | 2.5e9, 9.6e8 | Derived: the share of the MildSteel row's 190 GPa, Poisson 0.29 |
| Solid density, kg/m³ | 7,900 | The MildSteel row's |
| Resistance to rounds | 10 | Derived: the share of MildSteel's 800 |
| Friction | 0.5 | Unknown: the RHA row's |
| Crushing and both rate ratios | none | Unknown: no figure read. A crumpling test of sheet on battens would settle them |

## 5. How the stand-ins go

| Stand-in on the page | What replaces it |
|---|---|
| A third of what the tank loses goes into the wall | **It was wrong.** In the town wall's first two ticks the tank loses 190 kJ; the pieces carry off about 20, the mortar takes 0.1 (MEASURED). The belts still drive forward, so they take none. The blow is all the tank loses, less what the pieces carry off. Its level drops by 4.4 dB in the taste table, so it sounds as it does now |
| 300 kJ a wall for an 88 mm shot | The hole (section 3): 277 kJ |
| 3.7 MJ for its explosive shell | `ShellBurst.blast_j`, already on every player's machine |
| 7 kg of small rubble off each m² of torn brick | The drawn bricks' own landings. In the game a torn face sheds dust and no brick (`crumbs.rs:13`), because both chunks are still drawn whole. So a break without crushed chunks will have less debris than the page. Whether that changes is open on #602; the bed is right either way |
| Leaves: weight x speed³ | The air's drag on the drawn twigs, ½ ρ A v³. The chunk that carries each card is known (`Card::resolve`, `view.rs`) |
| Rubble under the belts: 2 % of the weight on it | **Stays, as `StandIn`.** The game has no law for what rolling over loose brick costs |

The page also takes the hull for a box. The game has its shape.

## 6. One event with `effects`

Both hang on `ShellBurst` and its tick; neither starts from the other. From the page's code (DERIVED, 0.91 kg of filler on earth):

| | After the burst |
|---|---|
| Flash | down to a third in 3.5 ms, a glow until 0.25 s |
| Blast, heard | distance / 340 m/s later: 44 ms at 15 m, 1.5 s at 500 m |
| Earth lands | from 0.7 to 4.2 s; half its landing energy after 3.1 s |

My blast recordings have fallen by 20 dB after 0.6 to 1.8 s (MEASURED), so the falling earth needs sounds of its own.

- **`effects` owns the formula of the falling earth.** From place, energy and seed it gives every clod: size, way, moment and speed of landing. A function without state; the picture and the sound both call it.
- **The sound only reads it**, once, as the burst is shown. It treats each landing like any other (section 2) and keeps no clod, time or count of its own.

On the page's burst that gives 737 clods (DERIVED; at 1,800 kg/m³, my assumption):

| | Clods | What is heard |
|---|---|---|
| Landing with 3 J or more | 269, with 99.5 % of the energy | Single clods, in 61 slots of 55 ms, grouped as in section 2 |
| Below 3 J | 468, thickest around 1.8 s | The bed. Its level follows what lands a second |

The heaviest come last: half the energy lands after 3.1 s. One thing `effects` has to add: the clod's mass, or the earth's density, which its page does not state.

**Recordings:** two loops of small stones and dirt falling, and 12 single falls of soil. All are CC0, so they may lie in any repository. They are cut and wait in `tmp/art/sound/break/earth/`; nobody has listened to them yet.

## Against this paper

- **A contact is guessed from a step in speed.** A long beam that swings down on one end changes its middle's speed little and will sound too soft. If that is heard, the step is taken at its ends.
- **A piece that lies between hull and wall** may be named wrongly: brick on steel or brick on brick.
- **The five-house figure is five times one recording**, not a recording of five.
