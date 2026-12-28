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
4. **Does a deeper bowl say how nearly the round went in?** Not now. It would tell everyone how close the shot was, which is a rule of play, and needs a byte on the wire. A question for Yan, later.
5. **Glowing when fresh, as on the page?** Left out: the record holds no time.
6. **Seeing through a hole in a thin skirt?** No, it is black. Seeing through needs a second kind of drawing, in the shadows too.
7. **Soot of a high-explosive burst, a round stuck in the plate:** stay with #144. The belt has its own shader and gets no marks.

**Not checked:** bowls on strongly curved parts in the game, where the struck shape and the drawn one differ a little; whether two more tables fit the weakest card's limit for one shader.

**Order:** the wear's price, its shared function, then this in one piece. Done when a hosted picture shows the three apart at ten metres on both tanks and the third arm is read.
