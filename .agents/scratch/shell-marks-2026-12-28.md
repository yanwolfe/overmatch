# A shell leaves a mark with depth (#593): the design

28 December 2026. The game's damage model, its visual layer only; the simulation reads none of it. Code read at 3f5d45612, shapes tried in a copy of the surface mock-up page on both tanks. M = MEASURED, D = DERIVED, A = ASSUMED. Nothing was timed.

## Today

- **Recorded for each hit** (`src/hull_marks.rs`): part, place, the shot's direction, the face's normal, the calibre of what marked the face, what the round did, the bare material's colour, a seed. The server keeps up to 50 a tank, sent to everyone; when full, the oldest of the smallest goes.
- **Drawn** (`src/vfx/hull_marks.rs`): a translucent square with a painted picture, two entities a mark. Nine sets of pictures made at start, 10.2 MB (D). It lies on top of paint, number and dust, knows none of them, and is lit by its own flat normal.

## The design

The tank's own shader works the mark out where the paint is decided. **The record already holds all it needs: nothing changes on the wire.**

| What shows | Comes from |
|---|---|
| Size | Half the calibre; the lengths below are counted in it |
| Direction, and length along the shot | The angle: 1/cos of it, capped at 4 as today |
| *Went in* | A tube along the shot's path, one calibre wide, black inside, a thin bright rim |
| *Stopped* | A bowl .55 deep, a lip all round, a broad ring of broken paint |
| *Bounced* | A trough .42 deep, shallower the flatter the hit; lip and thrown steel lie ahead of the shot |
| Where the paint is broken | 1.4, 1.7 or 1.3 times the mark's own width, plus 5 mm whatever the round: paint is a film and breaks by its own thickness |
| Colour inside; uneven outline | The struck material; the seed |

The depths, widths and the 5 mm are taste: one short table in data, in place of the 94 values the pictures are painted from.

**The mock-up had one crater for every outcome and found it in 26 steps along the view.** The copy has three shapes, each met with one square root: a bowl is a paraboloid, a hole is a tube. Where marks overlap the deepest wins, so they cut each other. Seen: the three can be told apart at ten metres in a 900-line picture; sizes from 8 to 122 mm follow one rule; a mark runs on across a weld.

**Finding the marks near a pixel.** A table by tank and part says in 8 bytes which of the tank's 50 marks reach that part, written when a mark arrives. A pixel knows its tank and part (`MeshTag`), so an unmarked part costs one read. Only parts that move together share a mark. Once parts are merged (#158), the part comes from the triangle's row, as for the wear.

## The cost

| | Today | New |
|---|---|---|
| Memory | 10.2 MB (D) | 0.34 MB: 64 bytes a mark, 8 a part, 64 tanks (D) |
| Each tank pixel | Nothing | One read |
| A pixel at a mark | Lit a second time, 4 pictures, up to 12 depth steps | About 200 operations and 2 reads of the noise a mark (D) |

Ten 88 mm marks cover 4 % of a tank's side (D). With that side filling the picture on LOW: **about 0.1 ms on a GTX 1650 with ten marks, under 0.2 with fifty** (D, from A: a quarter of the card's rated speed), and the squares' price goes. The mock-up's 5 to 8 ms close up (M) came from asking all 47 marks at every pixel and from the 26 steps; both are gone. **To measure:** a third arm in the wear's price test on the rented card, with 0, 10 and 50 marks on every tank.

A mark fades into its pixel's average as it nears a pixel's size: no preset, no distance of its own.

## Beside the wear and the ground

- **One number is shared with the wear (#222): how far the surface is gone here**, from paint through primer to steel. Edges and marks each give theirs, the larger counts, and one function turns it into colour, gloss and metal. The wear builds that function and brings the primer's colour, which the game's data lacks; the marks only call it.
- **Order in the shader:** paint and number, how far gone, the inside of the mark, then dust and mud, which a mark sweeps off round itself. #222's line "hit marks stay on top of the dirt" goes.
- **Files:** new `assets/shaders/tank_hits.wesl` and `src/tank_surface/hits.rs`, two calls in `tank_surface.wesl`. The record stays where it is.
- **The ground** shares only the colour of dust and mud (`ground_types.ron`). A shell's hole in the ground stays the ground's.
- **Goes in the same change:** `src/vfx/hull_marks.rs` and its painter (1,165 lines, tests included), the 94 values, their material and warm-up specimens, the decal arm of `terrain_shadowed.wesl`.

## Open, with what I would take

1. **#538 first?** Yes, on its own: on a moving tank the server puts a mark up to 0.3 m off (D), and depth makes that easier to see. It goes with the next server release.
2. **Does dust come back over a mark?** No. That needs a memory for each mark, which a late joiner lacks.
3. **How many marks?** 50, dropped as now.
4. **Does a deeper bowl say how nearly the round went in?** Not now. It would tell everyone how close the shot was, which is a rule of play, and needs a byte on the wire. A question for Yan, later; a stuck round (last section) asks the same in a coarser form.
5. **Glowing when fresh, as on the page?** Left out: the record holds no time.
6. **Seeing through a hole in thin sheet?** Yes, by the last section: a black hole in a fender reads as paint. It needs a second kind of drawing, in the shadows too.
7. **Soot of a high-explosive burst, a round stuck in the plate:** by the last section. The belt has its own shader and gets no marks.

**Not checked:** bowls on strongly curved parts in the game, where the struck shape and the drawn one differ a little; whether two more tables fit the weakest card's limit for one shader.

**Order:** the wear's price, its shared function, then this in one piece. Done when a hosted picture shows the three apart at ten metres on both tanks and the third arm is read.

## Shell types, stuck shells and lost parts (added 28 December, tried on the page)

A mock-up of the game's visual layer; none of it is in the game. Penetration, slip angles and two lengths in its table are stand-ins.

**A type is a row**: calibre; what meets the steel (width, length); the soft carrier round it; the charge that bursts on the face, how far off it goes, and whether it spreads flat first; fins. No type is named in the code. Five traits, each read from the row, need a line there:

| Trait | What it changes | Who has it |
|---|---|---|
| No body, only a jet | It cannot glance or stay; the hole is far smaller than the shell | HEAT |
| Longer than 8 widths | It wears away: a hole wider than itself, narrow and deep even when stopped; what sticks out breaks to a stub | APFSDS |
| A carrier over 3 mm wider than the core | A shallow bowl of its own round the core's hole | APCR, APDS |
| The charge spreads flat | A wide shallow dish, bare steel, a ring of soot, no hole | HESH |
| Fins | Their print, where the rod goes in within about 50° | APFSDS |

**Stuck** takes no chance: a round that fails by less than a margin (a tenth on the page, a taste) stays in its hole. **Parts outside** go by size against what hits: small ones are lost, long ones lose the length that was hit, sheet is holed. A rod whose clamp is lost falls, a cable sags from the next one. A cable is cut in every run that lies in the way.

**What the record would need** (D; a mark is about 24 bytes today):

| | Bytes |
|---|---|
| The round's row, in place of the calibre | 1 for 5 |
| Stuck: a fourth kind, and how far it stands out | +1 |
| A lost part: a bit each, apart from the marks | about 80 a tank on the Tiger, 68 on the T-34-85 (640 and 540 loose pieces, M) |
| A length cut from a long part | 4 |
| A hole in sheet, apart from the marks, at most 32 a tank | 12 |

Lost parts, cuts and holes live outside the 50 marks: a part must not come back when its mark is dropped.

**Seen** at 1, 10 and 30 m: at ten the types can be told apart, APDS, APFSDS and 20 mm by size alone; at thirty only soot, a dish and a bright bowl still show. **Not checked:** what cutting pieces out costs, and the game's own models, where a loose piece may not be a part of its own.
