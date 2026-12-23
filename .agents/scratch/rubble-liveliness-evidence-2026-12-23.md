# Is the rubble too still? Evidence (2026-12-23)

Subject: the game's track physics on the loose pieces a building breaks into, game state only.
Read-only: nothing built or run. MEASURED: a recording or a cited report's run. DERIVED: arithmetic
here. READ: code or data. ASSUMED: chosen here. "Pinned" is `src/track/contact/pin.rs`'s hold: every
axis locked, immovable to tanks and free pieces. Pinning landed 2026-12-16, the coarse 0.8 m bake
2026-12-10; **both first reached a release in 0.7.0-alpha.23** (READ, tags).

## 1. What pieces do today, and before

**Not recorded today:** a piece's position, its side of the track, its direction, or its verdict. The
split under / beside / ahead and the directions below are therefore from code or older probes. The
hosted census counts pairs of a belt's lower face and a piece. A pair with load is a free piece (the
code drops that row for a pinned one). A pair that overlaps without load is a pinned piece, or a
free one under an unloaded link: read it as an upper bound on pinned.

| hosted drives (MEASURED) | pairs a tick | free, loaded | overlap, no load (pinned at most) |
|---|---|---|---|
| two tanks on two heaps, 600 s, 6 drives | 14.7 to 26.7 | 5.7 to 14.1 % | 78.3 to 88.6 % |
| match, 600 s, 6 drives | 30.9 to 41.5 | 5.1 to 8.6 % | 86.6 to 90.2 % |
| single ram through a brick house or hall, 5 kinds | 3.4 to 9.1 | 20 to 42 % | 47 to 72 % |

- The rest (4 to 8 % on the long drives) just clears the face. Above and below 1 m/s read alike.
- House-heap probe at pinning, 63 coarse pieces, 3 starts (MEASURED): a pivot holds 26 to 33 pieces a
  step, about half the heap, and frees 0.6 to 2.5 a step under a station: 91 to 98 % of judged pieces
  pinned (DERIVED). A lone chunk or board under the belt: held 224 of 224 steps, 0.0000 m/s.
- Touched while frozen or asleep: none by design; a heap thaws the step before contact, a sleeper wakes
  (READ `src/debris/freeze.rs`). All loose pieces, latest build (MEASURED): 115 to 211 live, 17 to 82
  asleep, 61 to 194 frozen.
- Of pieces awake in a second, 27 to 41 % move 1 cm or more in it (MEASURED). Of woken spells, 39 to
  52 % do: 21 to 44 % for small pieces, 60 to 79 % for large.

| where | today | before pinning |
|---|---|---|
| under the track | pinned: no motion, except where the passing hull drags one, 65 mm in a step at most (MEASURED) | carried with the belt: a 57.7 kg brick chunk went 0.92 to 0.95 m in 10 s of slow pivot, about 40 % of belt travel; planks at 7 to 12 times belt speed, an artefact (MEASURED) |
| beside it | free unless something pinned stands on it; the side plates push it (READ) | the same, with the pile under the track moving too |
| ahead of the nose | shoved: fastest piece near hull speed on the approach, 3.3 to 5.2 m/s (MEASURED) | shoved |

**The same heap before pinning** (MEASURED, `coarse-chunks-look-2026-12-07`; sideways distance summed
over touched pieces, then the mean and largest for one). No such total exists after pinning.

| phase | fine bake, 454 pieces | coarse 0.8 m bake, 63 pieces |
|---|---|---|
| 40° pivot | 42.7 m; 0.27; 1.25 | 15.3 m; 0.44; 1.15 |
| straight | 20.3 m; 0.15; 3.59 | 2.5 m; 0.08; 0.54 |

So the coarse bake had already removed 27.4 of 42.7 m in a pivot and 17.8 of 20.3 m straight; pinning
can have removed at most the remaining 15.3 and 2.5 m (DERIVED). Part of the old motion was artefact:
rattle, throws to 15 m/s, pieces sunk in the ground, heaps that never slept.

## 2. By hand

Inputs. Tank 559 kN. Pressure 89.5 kPa (READ, the ground types' nominal) on a 0.725 m shoe (ASSUMED):
65 kN per metre of belt. Friction (READ, geometric mean of the rows, all `Unknown`): belt on brick
0.624, on wood 0.548; brick on soil 0.570, on brick 0.65; wood on soil 0.50, on brick 0.570. **Belt grip
on pieces is 0.62 and 0.55 in today's data, not 0.9**; both are worked. All below DERIVED.

| piece | belt load / weight | rest can hold | belt at full slip, data | at 0.9 |
|---|---|---|---|---|
| slab 0.8 x 0.8 x 0.25 m, 295 kg, on soil | 51.9 / 2.9 kN | 31.2 kN | 32.4: slides, +4 % | 46.7: slides, +50 % |
| the same on chunks | 51.9 / 2.9 | 35.6 | 32.4: stays, -9 % | slides, +31 % |
| brick-sized, 3.6 kg, on soil | 16.2 / 0.04 | 9.3 | 10.1: slides, +9 % | slides, +58 % |
| brick-sized on chunks | 16.2 / 0.04 | 10.6 | 10.1: stays, -4 % | slides, +38 % |
| cut board across the belt, 7.5 kg, on soil | 13.0 / 0.07 | 6.5 | 7.1: slides, +9 % | slides, +79 % |
| the same on chunks | 13.0 / 0.07 | 7.4 | 7.1: stays, -4 % | slides, +57 % |

- **Steady straight driving** asks 0.04 of the load, 13 to 17 times under what the rests hold. Flat
  pieces stay; badly rested ones tip and settle.
- **Full throttle** reaches the grip limit in first gear, second at the margin (0.66 of the weight before
  losses; third 0.46). There flat pieces on soil are pushed rearward.
- **Braking** to a locked belt drags them forward; a gentle stop moves nothing.
- **Pivot:** the belt slips everywhere, so the table's full-slip columns apply. Pieces near the track's
  ends should be dragged sideways, opposite ways fore and aft; a 40° turn sweeps an end about 1.5 m.
- **Tipping:** full shear moves the load's line by friction x height: 0.16 m on a slab (0.23 at 0.9) of
  its 0.40 m half-length. A slab loaded past about 0.24 m from centre rocks up if its rest grips.
- **Crushing:** no. At most 0.5 to 1.2 MPa on a brick lying on uneven matter, against 36.5 MPa (READ).
- **Cracking:** likely, for a slab bridging 0.8 m: 0.6 to 1.3 MPa in bending against 0.69 MPa (READ).
- **Settling:** a brick-sized piece should press into soil (bearing a few hundred kPa, ASSUMED), a slab no.
- No brick-sized piece exists as a body: the lightest masonry chunk is 88.5 kg in the house and 57.7 kg
  in the hall; house timber is 4.8 to 45 kg (MEASURED, current bakes).

**The pin's own test with the shear put in** (DERIVED: a port of `answer`, 1,500 random slabs settled on
3 to 6 chunk points, the belt over all or part of each). Share held: 81 % as shipped; 81 % at steady
driving; 74 % at 0.30; 62 to 68 % at 0.45; **45 to 49 % at full slip with today's friction; 29 to 31 % at 0.9**.
A model of one slab, not the heap: use the differences, not the levels.

## 3. Where the code holds a piece stiller than that, by visible movement removed

1. **The belt's shear is no load on the piece** (`Pin::grip` caps the hull's grip instead). Under full
   slip it holds 32 to 36 slabs in 100 that would go, about 51 at 0.9. It removes all dragging in a pivot,
   launch and hard stop.
2. **A pinned piece is an anvil, and the presses on it are not read:** the stop, side plates, hull and
   other tanks. 73 to 77 % of hull-to-piece pairs carry load on the two-tank drives (MEASURED; how many
   on pinned pieces is not recorded). Reading the stop's press would free 28.9 % of the piece-steps it
   bears on (MEASURED, shadow probe). Neighbours also jam against a pinned piece.
3. **The hold is whole and at once:** no rotation, no creep, and momentum gone in one step. A slab
   sliding on soil at up to 3.3 m/s stops dead when a station bears on it (DERIVED), and every piece
   below a pinned one is judged with it: half the heap in a pivot.
4. **Friction rows:** brick on brick (0.65) above belt on brick (0.624) keeps flat chunks on chunks still
   even with item 1 fixed. No drop from resting to sliding friction. All rows are `Unknown`.
5. **No cracking under a steady press, no sinking:** pieces crack only on landing; the ground is rigid.
6. **A free piece's push from the belt is limited** to its station's load and about 1.25 m/s of lift.
7. **Sleep** under 0.15 m/s and 0.15 rad/s for 0.5 s ends slow settling early: small. **Freezing**
   removes nothing a tank touches, since it thaws first.

Not a hold, but the largest measured loss: **the coarse bake** (section 1), with no small loose bodies.

## 4. Verdict and probe

- **As designed: yes.** The design says the belt slips over a pinned piece, "believable: still", and
  names `Carried` as the choice to make after the owner had felt it.
- **As it should: no,** in a pivot, a low-gear launch, a hard stop, and where the hull or plates push.
  Right for steady driving over flat pieces. Shoving ahead of the nose still works.
- **Next:** put the shear in the test (`Carried`), not a return to the soft run. It will disappoint
  alone unless belt-on-brick and brick-on-brick friction get sources: they decide 47 % or 30 % held.
- **Probe:** the house heap, three nudged starts. Climb at steady speed, 40° pivot, stop, first-gear full
  throttle, locked brake, then a side-swipe with the hull. Per loose piece per tick: pose; pinned, free,
  asleep or frozen; place in the hull's frame; station load; shear the belt asks against the cap;
  impulses from stop, plates and hull. Also log, changing nothing, the verdict with the shear in, at
  0.62 and 0.9. Read distance per touched piece against 0.44 m (pivot) and 0.08 m (straight).
