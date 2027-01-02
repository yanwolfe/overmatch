# Crushed rubble: from the page into the game (#431)

The game's environment destruction, game state only. A plan; nothing is built. Look: `tmp/art/heap/index.html`, pictures 3, 6, 8. Laws: `heap-design-2026-12-27.md`. Base: `park/fill-shown-now` (the branch). M = MEASURED, D = DERIVED, G = GUESS.

**Where the page is wrong for the game**
- **It cracks for half a second before it breaks.** The game's piece gives way within 1.4 to 4.4 mm (D, press-strength design), a few ticks at most, and a client hears of it about one tick ahead (D). So the cracks open *at* the break, while the track comes down. A blow gives no warning either: one course of events serves both.
- **It has two solvers,** one a full physics world, and **1.5 million triangles.**

## 1. What goes in

| Piece | Where, from what | Replaces |
|---|---|---|
| **Coming apart**, one entry: chunk, pose, velocity, which part, what pushes it | `view/crumbs/apart.rs`. `Crushed` now, the whole chunk; `Dust` and `Hole` later, the struck part | the scatter in `Rubble::crush` |
| **Clumps**, 1 to 7 bricks, about 18 a piece | Grouped from the wall's bond (`relief::Units`) at load, 10 to 20 ms (G), no file. Drawn as bricks in today's crumb table, with a mortar-coloured box inside | strewn bricks |
| **Half-size pieces**, 2 to 4 a piece | Cut by the asset build into `<id>.halves.ron`: 461 brick chunks in house and hall (M), 0.35 MB (G). Drawn as wall pieces are | nothing; the missing layer |
| **One solver** for both | `view/crumbs/bodies.rs`: the page's half-size law at 120 Hz, plus box against box. Reads drawn pieces, soles, hull and shown surface; nothing reads it | later, the crumbs' own motion |
| **Settled block**, one a crushable material | Settled once by the asset build in the game's Avian: 12,156 bits, 267 KB (D). A bit is a box with knocked-in corners, which today's shader draws. Refused on load if its shapes changed | strewn bricks |
| **Fine skin** | The branch's tile mesh, 8 to 16 cm lower | the smooth mound |

Not the client's Avian world: it steps at 32 Hz at the newest tick while pieces are drawn at the view's time, and offline it *is* the authority's world.

## 2. One piece, 25 cm thick, under a track

Times are falls and run-outs (D), none authored.

| After the break | Seen | With it |
|---|---|---|
| 0 s | Clumps and halves, still in place; joints open from the sole outward | crush sound |
| 0.1 | The track comes down 8 cm; clumps tilt off, halves are pushed out | `RubbleDust` where each edge of the sole crosses the piece |
| 0.2 | Clumps land, first bits at the foot | `CrumbLanded`: 27 J a clump, 3 J is heard (D) |
| 0.3 to 0.5 | Bits run out 30 cm, the skin rises after them. Under the piece both were there from the start, hidden | small rubble tape |
| 1 to 1.5 | Clumps lie still, or are brick where the track closed on them | dust thins |
| 2.6 | The last half lies still (M, page) | |

## 3. What the game cannot afford (LOW: GTX 1650, 1080p, 8.3 ms)

No GTX 1650 timing exists; figures lean on an M4, about its equal.

| | Page | Game |
|---|---|---|
| Triangles | 1.51 million (M), 1.7 ms (D) | 12 a bit: a full table of 8,192 is 98,000, 0.39 ms (D) |
| Bits | 6,600 to 9,900 on one heap (M) | one table for all heaps in sight |
| Moving at once | at most 154 clumps, 67 halves (M) | 128 bodies, nearest first: 0.2 to 0.6 ms a frame, 1.8 at the cap (G) |
| Halves at rest | 79 to 98 (M) | 12 a crushed m³ (D), at most 256 (G); oldest out of sight goes first |

- **Distance:** a bit goes when under 2 pixels: 3.5 cm at 17 m, 6 cm at 29, a brick at 120 (D, 45° lens). The sight's zoom brings it back.
- **Thirty tanks:** beyond about 40 m a piece turns to dust and bits at once. Over the cap it leaves halves and bits, no clumps.
- **A late joiner** gets the surface from the record and the same bits, at rest; no halves.

## 4. The server's half

Shuttle, 12 starts an arm (M): 99 % of ticks 18.1 → 24.3 ms; over the 31.25 ms budget 57 → 161 of 59,000. The rubble's own code is 0.45 ms of a slow tick. The branch's 2,355 ticks over 20 ms (main 1,433) are led by:

- **Pricing standing walls, 482** (main 34). In one logged start a roof piece lay still against a wall and was priced along about 100 directions every tick, 2.8 to 5.6 ms (M): `bounded.rs::pushes` takes every slightly different normal as a new direction. **First:** directions within 8° become one, the tolerance that law already uses for sides. Held to 1 ms: 24.2 → 21.3 (D).
- **Breakage, 420.** #637's landing 1 takes the support question out of the tick. Both held to 1 ms: 19.3 (D).
- **Contact solve, 1,453,** of which 1,195 in two starts. A contact patch costs what it does on main, but pieces have twice as many on the ground, 66 → 136 (D).

Measured again with #637's Carry on main, the same shuttle, 11 starts an arm and about 53,600 ticks each (M; single starts range from 15 to 59 ms at 99 %):

| | Main with Carry | + the rubble | + directions within 8° |
|---|---|---|---|
| Mean tick, ms | 5.6 | 7.3 | 7.5 |
| 99 % of ticks, ms | 29.0 | 30.6 | 28.8 |
| Ticks over 31.25 ms | 490 | 504 | 406 |
| Ticks over 20 ms | 925 | 1,830 | 1,831 |
| led by pricing walls | 837 | 870 | 448 |
| led by the physics step | 40 | 859 | 1,284 |
| Pricing walls, mean ms | 0.59 | 0.65 | 0.40 |
| Contact points a tick | 188 | 397 | 446 |
| Pieces awake a tick | 8 | 13 | 14 |
| Contact points a piece awake | 22 | 31 | 31 |

The physics step leads now: more pieces are awake, 1.7 times as many, and each has 1.4 times the contact points. First to try: a pour wakes every piece asleep over the cells that rose, at any height (`src/fill/world.rs`); wake only those whose own contact it changed.

**A coarser net is not proposed.** At 0.5 m the 99 % fell from 31 to 28 ms (M, 6 starts), only because fewer pieces stayed awake; at equal awake pieces it saved nothing (+0.40 ms, −0.44 to +1.30). Resting on fewer points saved nothing either (+0.2 ± 0.9). No lever on the solve is proven. Next place to look: 65 of the 93 pieces awake in its slow ticks hang together with a tank (M).

This does not hold up landing 1: 24.3 ms is inside the budget, the mean is 9.2 against a bar of 18.75.

## 5. Landings

The branch, 2,400 lines, took one bay 30 hours, hosted runs included (M); prices are G from that.

**1. It breaks, and leaves a middle layer** (one bay, 1 to 1.5 days). The branch merged with main; coming apart, clumps, halves, dust, sound; the mound rises over the run-out. Strewn bricks stay as stand-in. As its own commit: the 8° directions and a new pricing run.
- *Files:* `apart.rs`, `bodies.rs`, `crumbs.rs`, `heap.rs`, `view.rs`, `bounded.rs`, `warm_up.rs`, `tools/src/construction/`, the halves. *Goes:* the surface's jump.
- *Check:* the owner drives it. Tests: parts never exceed the chunk's volume; none leaves faster than what struck it, plus bounce; at rest nothing moves; the shown surface ends at the server's.
- *Risk:* nine files conflict with main (M). Clumps may read as loose bricks: then the mortar box is wrong, not the solver.
- *Dust is not in it.* It is raised and not seen, main's joint dust alike: the scene's 16 puffs all go to the falling wall's joints, a crushed piece waits 1.4 s for one or gets none (M), a puff covers 4 to 7 % of its square at half its life (M), and it is darker than sunlit brick. It goes to the effects' baked volumes, for joints and crushed pieces together.

**2. Every size** (one bay, a day). Settled block, lowered skin, run-out, treading, distance.
- *Files:* bake in `tools/`, its asset, `draw.rs`, `crumb_mesh.wesl`, `heap.rs`, `crumbs.rs`. *Goes:* strewn bricks, `broken_share`, `layer`, the crumbs' motion laws.
- *Check:* the driven heap beside picture 3.
- *Risk:* 12-triangle bits look crude close by; the block's 2.25 m repeat shows on a bare mound.

**2, as built.** The owner chose the page with loose bits beside today's (2 January). What it does is told where the code is: `view/crumbs/loose.rs` (the law), `flight.rs`, `forms.rs`, `beds.rs` (the budget), and `crumbs.ron` (every number). What differs from the plan above and from the page:

- **No settled block.** A bed of bits is drawn by seed under each node that rises and comes up with it: no bake, no file, no repeat.
- **One budget for all that is broken,** the new row Rubble saying how much of it is drawn: at the most 114,688, 180,224 and 311,296 triangles a pass (D). None goes while it stands out: five eighths of the budget may stay, and past that what would be missed least sinks, the farthest first, one 30 s old or more like a new one twice as far off, a loose bit before one of a bed twice as far. Two eighths are for what breaks meanwhile, and the last one is owed: every break has its lumps and a dozen bits of it. Where there is no room a mound stays without bricks, as high.
- **What can hide a tank is one for every level and from wherever it is seen to break:** 128 lumps on the move and 512 kept, 1,024 bits in the air, of which one break takes a third of the room left; and the mound. Far off only the loose bits are saved on. The fine rubble has a surface of its own, 10 cm under what tracks run on where a bed lies and up to it where none does; where a bed is to go it comes up over the bricks first. A bed covers the same share of the ground in 39, 69 or 94 bits a square metre (D): LOW lays nothing finer than a bat.
- **Twice as many bits in the air was tried and lost:** in a row of crushed pieces the stock of drawn bits ran out, and some piece broke into nothing.
- **Half-size pieces hold falls of 0.2 to 1.3 m,** not the page's 1 to 29 cm: with those a felled house kept 38 of them where it had kept 120 (M), and the owner wants the big pieces to stay.
- **Bricks and bats lie on each other and on clumps,** up to a centimetre in each other. They pass through shards, through the bricks laid in the top of a mound and through half-size pieces (`view/crumbs/stack.rs`), and each lies for as long as what it touches holds it (`held.rs`).
- **No cloud.** The effects' baked volumes are films of bursts and guns, sized by their energy; breaking masonry needs a slow, low one, sized by what is crushed (#649).

One house on HIGH, optimised build, hosted (M, one drive each; no two drives break the same pieces):

| | Driven through twice: before | after | Felled at once: before | after |
|---|---|---|---|---|
| Triangles, most | 72,912 | 219,856 | 92,688 | 262,144 |
| Draws, most | 15 | 26 | 16 | 32 |
| Bodies, most | 276 | 196 | 165 | 177 |
| The small rubble's own system: mean, ms | 7.0 | 4.2 | 15.6 | 7.5 |
| its worst frame, ms | 14.8 | 12.2 | 26.5 | 17.0 |

**The times are no fair comparison:** before ran on an AMD EPYC 7763, after on a Xeon 8573C, and the same code differed by half again between two Xeons. That it costs less than before is likely, by how much is not known.

**Moving the bits on several threads was tried and lost:** in the same run the mean was 5.4 ms with it and 5.1 without (M), and three of the four runs with it had single frames of 15 to 61 ms, which neither run without it had. Why was not looked into.

**3. A blow does the same** (half a day, after #637's landing 3). `Dust` and `Hole` use the same entry, with the record's volume.
- *Files:* `apart.rs`, `crumbs.rs`. *Goes:* struck chunks that just vanish.
- *Check:* a shell and a hull through one wall.
- *Risk:* it needs the speed #637 plans to record with a hole.

## 6. Not worth taking

The physics world; slumps settled beforehand for unwatched breaks (dust and distance cover them); halves of 1,050 triangles; 93 bit shapes; the "more fine brick" variant; wheels as bodies and the page's track.
