# Client-side small rubble on broken houses: a paper study (#431), 2026-12-23

Subject: the look of the game's building destruction, view only, game state only. Nothing was built or run.
MEASURED: a cited run, or a count here from shipped data. READ: source or a cited document. DERIVED: arithmetic
here. ASSUMED: chosen here. JUDGEMENT: opinion.

**What it said of where crumbs come from was wrong and is taken out:** a cracked joint loses nothing the
server removes, so its crumbs were drawn twice. `drawn-rubble-fresh-look-2026-12-23.md` replaces it: loose bricks
are the units of the chunks the server crushed.

## Answer
- **Build instanced crumbs on a simple client motion law, plus a little low dust.** Reject client physics bodies.
  Keep shader press marks as the second slice.
- **It fixes "nothing reacts", not "nothing gives".** At the default 18 m camera I expect it to remove about a
  quarter of the rigid feeling, and more close up (JUDGEMENT). The ride does not change at all.
- **Risk:** lively crumbs round a block that stays still under a tank can make the stillness easier to see. The
  clip has to test that first.

## 1. What a client knows when it draws
Everything below is drawn at one shared cursor, so hull, belts, pieces and breaks agree (READ ADR-0037).

| Known | Where (READ) |
|---|---|
| Each fallen piece's pose, its chunk numbers, its birth and retirement ticks | `DebrisPose`, `Piece`; chunk numbers survive a split |
| Each chunk's hull, volume, mass, material; each joint's area, centre, normal | the construction file, on both ends |
| Each crack, parting, hole and spent chunk, with its tick; a late joiner gets the whole list | `Ledger` to `Record` |
| Each tank's drawn pose, and each belt's speed and phase | `Position`, `Rotation`, `TrackDrive`, interpolated |
| Each shoe's drawn pose, and the hulls of drawn pieces near each tank | `BeltFrames`; `DrawnPieces::near` fills a `HullField` the drawn belt already rests on |
| Terrain height, ground type, the tank's mean ground pressure | `HeightGrid`, `GroundTypes`, `tank_ground_pressure_kpa` |

So shoe contact and shoe slip can be derived: a sole lying on a drawn hull, and its motion over that hull.
**Missing:**
- which pieces are held or free (`Pins` is server only); a client sees only whether a pose changed;
- contact points and forces, belt on piece and piece on piece; mean ground pressure would stand in for load;
- how hard a piece landed (`LandingLog` is server only) and what caused a crack;
- piece velocity and hull turn rate: neither is sent, so both come from drawn poses. `LinearVelocity` is applied
  on arrival, ahead of the cursor, so crumbs must not read it;
- history: a late joiner can place crumbs but not know how they were trodden. Track prints already accept this.

**None of this blocks a first version.** The record's crushed chunk with its lay is enough.

## 2. Three ways

| | A. Instanced crumbs, own motion law | B. Small client physics bodies | C. Shader marks and stains |
|---|---|---|---|
| How | One table of crumbs, each fixed to a chunk or the ground until a shoe, a tilt or a falling piece moves it; then it is thrown, lands and is fixed again | Avian boxes against moving copies of shoes and pieces | Pale press and scrape marks on chunk faces; brick fines in the ground's print layer |
| Driving over | Crumbs under a shoe roll with it or squeeze out; those at its edge hop aside | Crumbs squirt out, some violently | Shoe-shaped pale marks stay behind |
| Pivoting | Crumbs are dragged along the shoe's slip and pile at the edge of the arc | Similar, noisier | Curved scrapes, the best of the three here |
| Shoving | Crumbs ride a moving piece, then slide off past about 33° of tilt | The most natural tumble | Almost nothing |
| Honest limit | Crumbs do not push each other; no real piling | Crushed between two things that cannot yield | No outline, nothing leaves its place |

33° is the angle whose tangent is brick's friction of 0.65 in `materials.ron` (DERIVED).

**Cost (DERIVED; nothing here was timed).** Each stage (main thread, render thread, GPU) has 8.33 ms.

| | Low, GTX 1650, 1080p at 75 % | Medium, RTX 4060, 1080p | High, RTX 5070, 1440p |
|---|---|---|---|
| A: crumbs kept | 8,192 | 8,192 | 8,192 |
| A: GPU, 18 m camera / close up | 0.7 / 0.7 ms | 0.2 / 0.2 ms | 0.2 / 0.2 ms |
| A: main thread, each 256 crumbs in the air | 0.27 ms | 0.21 ms | 0.17 ms |
| Dust, 16 sprites, GPU, 18 m / close up | 0.04 / 0.5 ms | under 0.2 ms | under 0.2 ms |
| C: 16 marks a chunk, GPU, close up | 0.2 ms | under 0.1 ms | under 0.1 ms |

- **GPU inputs:** 24 vertices a crumb at 200 operations, in the main pass and each shadow cascade (two on Low, three
  on the others; no depth prepass draws): the full table is 0.39 ms on Low, 0.05 to 0.1 on the others, whatever is in
  view. 500 a pixel, twice over for small triangles, for the 1,600 bricks of one house in view at 18 m, 66 pixels each
  on Low; 10 % of the card's peak rate reached. All ASSUMED; card peaks are from memory (3.0, 15, 31 TFLOPS). Close
  up, crumbs cover 35 % of the screen but replace pixels already paid for, so only half as much again is added.
- **CPU inputs:** 256 crumbs in the air × 30 hulls × 20 ns (ASSUMED) = 0.15 ms on the M4, scaled by the preset note's
  1.76, 1.38 and 1.11. Crumbs at rest cost nothing but their place in the table. Nothing caps how many fly: a house
  crushed whole in one tick is 1,600, 1.7 ms on Low while they fall; the full table 8.7, which a player who joins
  after five such houses pays until they have landed.
- **B:** three hosted 30-tank drives gained 13 to 58 awake pieces and 0.57 to 1.49 ms, so 18 to 44 µs a piece; the
  builds also differ, so this is rough. 256 bodies is 5 to 11 ms a tick. At a fifth of that for plain boxes
  (ASSUMED) it is still 0.9 to 2.2 ms, on the 27 % of 120 fps frames that carry a 32 Hz tick.
- **Why B loses anyway:** our own notes record light pieces thrown at 50 m/s when squeezed under a belt (READ
  `pinning-direction-2026-12-12.md`), and a client's pieces have no bodies, so every one near a tank would need a copy.

**How A is drawn (READ Bevy 0.20.1 source and `src/track/belt_draw.rs`).** The belts' pattern fits: one mesh holding 512
crumbs, a fixed-size `ShaderBuffer` table found by `MeshTag`, and a `MaterialExtension` that places each crumb in the
main pass and the shadows. 512 crumbs at 32 bytes are 16 KiB, and sixteen such tables hold them all.

**Rules that keep crumbs from being misread:**
1. A crumb is one brick or half of one. The smallest server chunk is over twice a brick's length: 0.62 m long in
   brick, 0.84 m in timber (MEASURED here over `house_1` and `hall_1`).
2. One layer deep. Crumbs never bridge a gap.
3. Presets change neither the crumbs nor the dust, because what is drawn decides who is hidden. Dust stays thin,
   below the belt's top run, and in its own ring of sprites, so it cannot push out firing effects.
4. No collider: aiming, the camera's ground ray and rounds pass through.

## 3. Where the crumbs come from
- **A crushed chunk** is the source: `drawn-rubble-fresh-look-2026-12-23.md`. A cracked joint gives dust alone.
- **Timber:** no dust worth drawing, about four splinters a break (10 mm of length lost, ASSUMED).
- **Resting:** a crumb is fixed to a chunk number and a point on it, not to a piece, so it stays put when a piece
  splits. It is re-checked only when a chunk near it is drawn elsewhere: it rides along, slides off past 33°, falls
  if its chunk is spent, and is pushed aside or buried by another that moves onto it.

## 4. How shipped games split it
- **Rainbow Six Siege** ([GDC 2016 slides](https://media.gdcvault.com/gdc2016/Presentations/LHeureux_Julien_Art_Of_Destruction.pdf), READ; slides only, no speaker audio).
  Wall destruction is "deterministic and replicated". Loose debris is not replicated: it is "always small" and "ignored by
  gameplay". Pieces are instanced stand-ins, "recycled aggressively", boxes only, and do not collide with each other.
- **World of Tanks 1.0.** Fragment destruction is a graphics option: "fragments remain" with it on, and players with a weak
  processor are advised to turn it off ([settings guide](https://worldoftanks.eu/en/news/general-news/update-1-0-graphics-settings/), READ); it shows
  only from the High preset up ([release notes](https://worldoftanks.eu/en/content/docs/release_notes/release-notes-10/), READ). An option one player
  can switch off cannot be shared state (DERIVED; I found no line where the studio says so). Fragments use their own collision shapes
  ([Intel and Wargaming paper](https://www.intel.com/content/dam/develop/external/us/en/documents/world-of-tanks-1-0plus-enrich-user-experience-with-cpu-optimized-graphics-and-physics.pdf), READ).
- **Engine practice,** Unreal: "All small debris is rendered by Niagara on the GPU" ([docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/chaos-destruction-optimization?application_version=5.6), READ).
- **What differs for us:** I found no game that rests client crumbs on large server pieces a tank drives over, so
  section 3's resting rule has no precedent to copy.

## 5. The smallest version worth the owner's eye
**Scope, one lane:** way A on brick only: the units of crushed chunks, pressed and dragged by shoes, riding and sliding off
pieces, plus 16 dust sprites. One setting. No timber or marks.

**The clip:** one scripted drive on a broken `house_1`, the same drive in both halves, side by side, labelled BEFORE and AFTER.
Three beats of about 8 s: drive over, pivot on top, shove the edge. Each beat is shown at the default 18 m and then close up. Caption: "watch
the small rubble at the tracks". On Low at 18 m a 250 mm brick is 14 pixels
long (DERIVED, 45° lens), so the player reads single bricks.

**How it is judged:** by the owner's eye on the clip, then by driving it, since rigidity is felt in the hands.
- Does the heap answer the track at 18 m, or only close up? If only close up, stop: it fails at the camera players use.
- Does the block under the track now look more still than before? If so, the server side comes first.
- Absurd ends: crumbs that flow like water, pop in, poke through a track, look like an obstacle, or hide a piece.
- Cost: under 1 ms on the frame, taken on the M4 (close to a GTX 1650) in a quiet night run.

**What it cannot fix.** The big pieces under the track still do not shift, sink or crack, and the hull still climbs them as if they were
bedrock. That needs the server: held pieces that crack under a tank's press. If the owner's complaint is the ride, do that first.
