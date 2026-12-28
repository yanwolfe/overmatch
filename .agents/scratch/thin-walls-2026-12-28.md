# Thin walls: what a sheet takes from a round and its debris

The game's damage model, game state only. #510, on paper, not built. Fire (#526), shells with their own pools (#499) and the gas law wait for it.

**In short.** One law and one correction. The correction: `ResistanceCharge` puts the thin-plate share on the whole force, and it belongs on the strength alone, since the piece cut out of a sheet must still be thrown forward (`inside-build-order-2026-12-28.md`, § 3). Every figure below is worked with that. The debris side is wrong in one place: a field's direction stops at the first hard body, however thin. Give debris a size, let the same force law decide what it keeps, and today's rule becomes the case above 5 to 10 mm. What is new in the data is the owner's figure: a hollow part carries its wall's thickness and names what stands in it.

**Labels** as in the papers before. The figures come from `sheet.py`, `sheet2.py`, `boxes.mjs` and `cross.mjs` in `tmp/art/reloading/chain/`, not in the repository.

## 1. The law

**Debris is a bundle of small rounds.** Every direction of a cone or a burst stands for equal pieces of one mass, flying at the speed its source already knows: the round's exit speed for a cone, carried and sideways speed together for a ring. A sheet takes from a piece what the corrected law takes from a round of that mass and width. By today's code a 10 g piece at 530 m/s would keep 91 % after 1.5 mm instead of 78, and 42 % after 4 mm instead of 25. The direction flies on with the share of its energy the piece keeps, and ends when that is zero. A part with an HP pool gets what was lost in it, not the whole.

**A hollow part is its shape and one number.** The line enters the shape and leaves it. The first `wall` of the way (longer when met at a slant) is sheet, the last again, and between them lies what the part holds: air, a liquid by name, or nothing said because other parts stand in it, such as shells. No inner surface is modelled. A flat sheet needs no such number: a slab of its true thickness, as today.

**Fuel** counts by its density alone. Matter has a density and a resistance, and the second may be nothing. A tank holds it until its HP pool is empty, then air.

| Number | Start | Job |
|---|---|---|
| A piece of debris | 10 g, a lump of steel 13 mm across, blunt | `StandIn` for the missing spread of sizes; 1 to 30 g tried |
| Its speed | From the source | None new. A stowed shell's burst has none yet: 530 m/s, the ring's at rest (ASSUMED) |
| Wall of a fuel tank | 1.5 mm | `Derived` for the Tiger's lower tanks: at most 1.5 to 1.8 (comment on #526). ASSUMED for the rest |
| Tiger's turret floor | 4 mm | `StandIn`; no sheet thickness was found for either tank |

## 2. What a piece keeps

DERIVED, share of its energy, met square:

| | 260 m/s | 400 | 530 | 700 |
|---|---|---|---|---|
| Sheet, 1.5 mm | 59 % | 74 | 78 | 81 |
| Empty box, twice 1.5 mm | 24 | 51 | 60 | 65 |
| Fuel tank full, 16 cm of diesel | 0 | 0 | 3 | 6 |
| Fuel tank full, 51 cm | 0 | 0 | 0 | 0 |
| Floor, 4 mm | 0 | 0 | 25 | 42 |
| 10 mm of plain steel, 13 mm of armour | 0 | 0 | 0 | 0 |
| Board, 25 mm spruce | 0 | 24 | 51 | 65 |
| Half a brick, 12 cm | 0 | 0 | 0 | 0 |

- **One law does for sheet, tanks, floors and the boards of a shed.** Brick, hull plate and bulkheads stop debris as they do today.
- **Size matters most.** At 530 m/s the 1.5 mm sheet lets 43 % of a 1 g piece's energy through and 86 % of a 30 g one's.
- **Checked against an outside formula:** THOR for mild steel stops the 10 g piece at 530 m/s near 5 mm, as ours does, but leaves it less on the way there: 49 against 78 % after 1.5 mm. Its constants are READ in excerpts (Felix, Colwill and Harris 2022, doi 10.1177/1548512921995560; units from Greenspon, AD0728868), its range of validity is not.

## 3. Worked cases

- **T-34-85, a cone behind the side plate, the front tank between it and the crew.** Full, the fuel takes all of it; empty, more than half goes through. A full tank shields the crew until it burns. The Soviet trials of 1944 saw the same: full tanks stopped shell pieces quickly (READ in translation).
- **The 88 mm round through that tank.** Each sheet costs it about 13 kJ of 3 MJ, 51 cm of diesel 420 kJ (DERIVED): it goes on.
- **Tiger, a burst in the floor racks.** The turret floor stops slow debris and lets a quarter of the fast through to the turret crew. Under today's rule a real floor stops all of it, a drawn one nothing.
- **The shell chain.** With closed boxes of 1.5 mm sheet the knockouts move by at most 3 points of a hundred (SIMULATED, 600 hits a row). Only sheets that take half would show, by up to 11.

## 4. Four things in the round's march that sheets would break

Harmless while every part is thick. Each needs its change first.

1. **The fuze.** Any body a round leaves restarts a running delay. With sheets inside, the burst lies 0.6 m behind the last one (at 400 m/s), perhaps out of the tank. The fuze should read the speed lost across a body (`inside-build-order-2026-12-28.md`, § 4).
2. **Debris from fuel.** A cone counts all the energy lost in its body by the strength of the last layer. Diesel before a sheet would throw a 50 HP cone off that sheet (DERIVED). Each layer's loss should count by its own strength; fuel has none.
3. **Own density.** The march scales a material's inertia by its strength, so a liquid costs nothing. The design ("Kinetic rounds" in `construction-destruction.md`) already says own density, not built; `shells-on-walls-2026-12-28.md` asks for it too. It moves results in brick and clay, so it is a change of its own.
4. **Cones nobody notices.** Every sheet left behind throws one: 1.5 HP in all for 1.5 mm at 770 m/s, over 32 directions. Proposal: a body whose cone would emit under 2 HP throws none, and the line keeps that energy (`Resolution`, for cost). The design refuses to drop fields because small ones add up; here four sheets add up to 8 HP at most.

## 5. Which parts become real

A part is worth it when it has a job to lose, or when what stands behind it notices.

| Part | Verdict |
|---|---|
| Fuel tanks, 4 and 8 | Real: hollow, filled |
| Radiators, 2 and 2 | Real: a light solid block, no wall figure; its core's weight is not known |
| Tiger's turret floor | Real once a drawing gives its thickness: a plate between racks and crew |
| Engine bulkheads | Real today. The T-34-85's 10 mm is a stand-in for sheets of unknown thickness (the manual only calls some removable); at 3 mm half would go through |
| Shell boxes, floor bins | Drawn: they change no odds |
| Oil tanks, engine room's inner walls | Drawn until their loss means something |
| Seats, radio, pipes, gun guard, batteries | Drawn |
| Outside: mudguards, bins, boxes, drums | Drawn. Made real, an explosive shell would burst on a mudguard. True to life, and felt at once, so a question of its own |

**Already real and thin:** the T-34-85's 5 mm periscope housings and the Tiger's 6 mm smoke launchers would let fast debris through where they stop it today. By #605's list nothing else on either tank is thin enough to change.

## 6. Believable and absurd

| Case | Believable | Absurd |
|---|---|---|
| Debris at a sheet of 1 to 2 mm | Weaker behind it, still felt | Stopped like armour; unchanged |
| Debris at hull plate or brick | Stopped | Anything through |
| A full fuel tank before the crew | A good shield | No shield; still one when empty |
| A wooden shed | Debris comes through the boards | The crew behind it safe |
| An armour-piercing shell with a filler | Bursts inside, sheets or not | Bursts behind the tank because of a fuel tank's skin |

## 7. Cost, wire, order

- **Shapes.** 10 more on the T-34-85, 7 on the Tiger, beside about a hundred each has today; the tanks' and radiators' closed shapes have 12 to 24 triangles each (MEASURED on our models), shared by all tanks of a kind.
- **Directions.** Of a burst's lines from the racks 12 to 15 % meet one of these parts (DERIVED), so a throw should cost 15 to 20 % more (ESTIMATED). A throw of 32 directions takes about 0.37 ms (DERIVED between two MEASURED figures of October). Thirty tanks firing every 7 s throw some 13 a second: about 1 ms more in a second. To be measured in the bay.
- **Wire.** None. The record gains no field; an emptied fuel tank is its HP pool.
- **The penetration camera** draws fields from a depth picture that knows only the first face. Leave parts under 5 mm out of that picture: it then shows the field a little too bright behind them, instead of black.
- **Order:** `inside-build-order-2026-12-28.md`.
- **What goes.** "The first hard body entered stops the direction" in the design's § 5 and in `first_solid`; the note that thin skins stay decoration because debris stops at them.

**Soft bullets (#605).** The same equation with a width that grows as the core spreads; it needs a law for the spreading, not another one for the sheet.

**Missing:** the size and spread of debris behind armour (searched, no figure for full-calibre shot found), every sheet thickness inside both tanks, the radiators' weight.
