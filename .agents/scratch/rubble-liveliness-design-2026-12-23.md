# Rubble liveliness: should a held piece move? (#354), 2026-12-23

Subject: the game's track physics on the loose pieces a building breaks into, game state only. A
paper look: nothing built or run. MEASURED: a cited report's run. DERIVED: arithmetic here or in the
cited note. READ: a file. EVID is `rubble-liveliness-evidence-2026-12-23.md`, DESIGN
`pinning-design-2026-12-11.md`, DIR `pinning-direction-2026-12-12.md`, READINGS
`pinning-slice-1-2026-12-11.md`, PRESS `pinning-stop-press-2026-12-16.md`, BEACH
`tank-held-by-rubble-2026-12-03.md`, PLANKS `hosted-planks-2026-12-23.md`. The client half has its
own note; here it is only compared. Budget: 31.25 ms a tick, 18.75 mean allowed, the heaviest match
16.50 (MEASURED PLANKS): 2.25 ms free. An awake piece costs 18 to 44 µs a tick (DERIVED PLANKS:
Avian's step growth over awake-piece growth, three 30-tank rows), so that is 51 to 125 pieces.

## 1. Answer

- **It behaves as designed.** DESIGN §1: "A piece the belt would carry stays." Its risk 1 left "a
  heap of pinned chunks rides like fixed rubble" to the owner's eye.
- **"Held still" is right across a piece's rests and wrong along them** (section 2), yet pinning
  took the smaller half of the motion and the 0.8 m bake the larger (section 3). Pick: D.

## 2. The premise: held, but only across the rests

- **Across its rests a piece must be held.** There the solver fails: one station's 12.4 kN sinks a
  3.7 kg piece 147 mm into its rest (DERIVED DIR), and pieces left at 50.8 and 59.1 m/s (MEASURED).
- **Along them nothing forbids motion.** Friction cannot drive a body past what drags it. The true
  state is a piece between two friction cones, the belt's above and its rests' below: it stays with
  the stronger and slides on the weaker. `pin.rs` names the gap as a StandIn ("the belt's shear is
  no load: it is capped instead"); #446, a held piece's rest on a moving body never slips, is the
  same missing slip seen from below.
- **The law's speed.** Over a step, `m(v' − v)/Δt = belt friction(v') + rest friction(v')`, each
  inside its cone, solved for the end speed, which passes neither the rests' speed nor the belt's. A
  slab on soil gains 0.13 m/s a step (DERIVED: 1.2 kN net on 295 kg, EVID); on chunks it stays.
- **The test has no load scale.** Reactions inside cones grow with the load, so a piece that rests
  under its own weight rests under any press inside its base: 81 % of settled slabs are held as
  shipped and at steady driving (DERIVED EVID). The heap answers 57 t as it would a handcart. Only
  two laws make the tank matter: shear (its motion) and strength (its weight).

## 3. What "impossibly rigid" is made of, and what gives it back

Sideways travel summed over touched pieces on the house heap, before pinning (MEASURED EVID): a 40°
pivot 42.7 m with 454 fine pieces and 15.3 m with 63 coarse; a straight pass 20.3 and 2.5 m. Part of
both was artefact (rattle, throws to 15 m/s). Today a held piece reads 0.0000 m/s.

| part of the loss | size | given back by |
|---|---|---|
| small loose bodies, gone with the bake | 27.4 of 42.7 m (64 %) in a pivot, 17.8 of 20.3 (88 %) straight | C alone, as look. No server option has them: the lightest masonry body is 57.7 kg |
| a held piece never slides | at most 15.3 m (36 %) and 2.5 m (12 %) | A, in part: full slip frees 40 to 44 % of held slabs on today's friction, 62 to 64 % at belt grip 0.9; steady driving none |
| a held piece is an anvil to stop, plates, hull and other tanks | in no travel total; the stop's press alone would free 28.9 % of the piece-steps it bears on (MEASURED EVID) | PRESS, on paper for the owner; then DESIGN's slice 2 |
| load never breaks a piece | no travel: the ride and the stuck tanks | B |

So A returns at most 6 to 7 m of the old pivot's 42.7 (14 to 16 %), 9 to 10 m at 0.9, and nothing
straight (DERIVED, rough: EVID's one-slab shares on a heap's total). B returns none of the travel.
C can show all of the first row and changes nothing a tank feels.

## 4. The options

**A. Carried: the belt's shear is a load, and a held piece slides on its rests (server law).**
- *Truth:* section 2. The test takes the shear the belt can ask. Rests stick: still. Rests leave a
  slide open, every pressed point pressed: carried at the law's speed, written by the pin, axes
  locked, the solver never moving it. A point opens: free. No threshold but the cones.
- *Seen:* at steady speed nothing new, rightly. Pivot, first-gear launch, locked brake: flat pieces
  on soil go with the belt and pile at the track's ends; on chunks they stay unless belt grip beats
  brick on brick, a 4 to 9 % margin between rows that are all `Unknown` (EVID). Shoving: as now.
- *Cost:* one more six-unknown solve a held piece whose cap binds, 0.7 to 1.0 ms at worst a tank
  (DERIVED DIR §4), on a pin of 94 to 353 µs (MEASURED READINGS, local); a cast a carried piece;
  and moved pieces rest later, 18 to 44 µs a tick each while awake. Unknown on the host.
- *Network:* a still piece sends nothing; carried, a 28-byte pose a tick (READ `publish_poses`,
  `WirePose`): 9 to 13 kB/s a pivoting tank a client (DERIVED: 10 to 15 of 26 to 33 held).
- *Throws, held tanks:* speed is bounded by the belt's (4.2 m/s spinning, BEACH), so pieces leave
  rearward at up to that. A mover enters what this step's points do not report unless it is cast
  (the phasing ban), and at rank 1 it is an anvil in motion to free pieces and other tanks. Held
  tanks likely rise: belts drag their own footing out while the pieces under the hull hold.
- *Rounds:* 4 to 6, by pinning's own history; #446 and what strikes a held piece are one design.
- *First experiment:* EVID's probe: log, changing nothing, the verdict with the shear in, on the
  heap; then one arm handing the pieces the shear frees to the solver. Refuted if the heap frees few
  more than today's 0.6 to 2.5 a step; no one-round law if timber passes belt speed + 1.25 m/s.

**B. Strength: a press asks a loose piece's section (server law).**
- *Truth:* standing matter parts at its strength and a landing piece cracks from its blow; a
  resting piece under a press is asked nothing (BEACH; #453 is the standing twin). Inputs exist:
  a held piece's rest reactions (the pin's solve), a free piece's press under stop, hull or another
  tank (`contact_transfer`). A flat slab is one patch: bedded. Any press asks, at any size or mass.
- *What breaks:* a piece with joints parts there by the splits that exist (cut timber, groups of
  cells), bodies bounded by the bake. A single cell has no joint: (i) cut it in two at run time,
  both bodies; or (ii) it leaves the server, as a crush already removes matter, and the client
  draws its bricks. (ii)'s smells: the bake's pitch decides what leaves, and no bed stays behind.
- *Seen:* over a heap, a slab or board bridging others cracks and drops under track or belly; bedded
  pieces carry the tank as now. Pivot: survivors still held. Shoving: a jammed piece cracks.
- *Size:* under a belt, marginal: 0.6 to 1.3 MPa in a bridging slab against 0.69 (DERIVED EVID), one
  crack ending it as stress falls with the span squared. Under a hull, far past: 255 kN on a piece
  (MEASURED BEACH) is 6.1 MPa in a 0.8 m slab: four halvings, 16 pieces of 18 kg, if it stays whole.
- *Cost:* the check is arithmetic on numbers already solved; the cost is bodies. (i) adds one a
  crack, (ii) removes one a failure. Groups judged through the part solve every step are unpriced;
  the landing rule's 65.9 ms tick (MEASURED PLANKS) says slice 1 takes closed-form checks only.
- *Network:* (i) a carrier and a cut on the wire a split; (ii) one event, and a pose stream ends.
- *Throws, held tanks:* the cure the stand-in points at: 34.9 to 40.5 s on the belly fell to 0.0
  with a 20 to 30 kN cap (MEASURED BEACH, an instrument that let the hull overlap). (i) puts
  lighter pieces under rigid faces, the solver's weak range; (ii) takes pieces out from under them.
- *Rounds:* 2 to 3 for jointed pieces; then (ii) 2, or (i) 4 to 6 through bake, server, wire, view.
- *First experiment:* one stuck drive again with BEACH's per-piece record, landing nothing: each
  piece under the hull, its material, joints or single cell, press and stress against its row.
  Refuted for the stuck tanks if those pieces sit under their strength.

**C. The client half alone (server unchanged).**
- *Truth:* none on the server. *Seen:* driving over, pivoting or shoving, small pieces, grit and
  dust move by the tracks, on each client apart; pieces of 57.7 kg and more stay as rigid as now,
  and the heap a tank leaves is the heap it met. *Cost, network:* none on the server; none on the
  wire where it is seeded from what is already sent. *Throws, held tanks:* the stuck tanks stay.
- *Limit:* it draws only matter no tank or round meets, and never re-poses a server piece: another
  player's hull or round would contradict it. *Rounds, experiment:* the other note's; a pivot clip.

**D. The mix: C for small pieces, B on the server, A held back.**
- *Truth:* weight starts to matter. The server says where and when a piece left its building or a
  cell failed; the client turns that into bricks nobody can act on. Held pieces stay still.
- *Seen:* over a heap: a crunch, a drop, small pieces scattering. Pivot: small pieces swept, big
  ones still. Shoving: small pieces ploughed, a jammed big one cracks. *Cost, network, throws, held
  tanks:* B's; (ii) leaves fewer bodies than today. *Rounds:* B's 4 to 5, C beside it. *First
  experiment:* B's table and C's clip.

## 5. The two missing truths, and the small wins

- **Which explains "impossibly rigid"?** Both, in different halves. The owner's words (shuffled,
  pushed sideways, disturbed) are motion: the bake's small pieces first, the shear second. The
  stuck tanks are strength, and are older than pinning (BEACH: held on main on 3 December).
- **Which first: strength.** It answers the worse fault, has a measured stand-in and can lower the
  piece count. The shear returns at most a sixth of the old pivot travel, on unsourced data.
- **Does one make the other cheaper?** Strength first leaves fewer, flatter pieces under a track,
  the shear law's simple case, and reads the pin's own solve. Shear first makes strength more
  urgent: belts dig while the hull's pieces hold. Neither removes the other: a pivot on bedded
  slabs moves nothing without the shear. Piece count and tick: B's *Size* and *Cost*.
- **Small wins with no new law.** On the server none moves a held piece: each way is a law term
  (the shear, #446's slip, what strikes it). Two are real: sources for the friction rows, which set
  today's cap and decide whether *Carried* frees 32 or 51 held slabs in 100 (EVID); and client
  dust, grit and sound where a slipping belt crosses pieces, sized by the slip (the other note's).

## 6. Recommendation: D

1. Client small pieces for the look: the largest measured loss, owed since the bake, no server cost.
2. Strength next on the server, jointed pieces first; single cells to the owner, my pick (ii).
3. *Carried* stays on paper until the friction rows have sources and the shadow print is read: right
   in principle (section 2), poor value today.
4. The stop's press (PRESS) keeps its own track: it is the anvil's first term.

**What would change my mind.**
- Sourced friction puts belt on brick well over brick on brick: *Carried* frees half the held slabs
  and moves ahead of B's single cells.
- A's solver arm keeps 4.8 kg timber under belt speed + 1.25 m/s on three starts: A is one round.
- B's table shows the pieces under a stuck hull below their strength: B frees no tank, and the
  missing truth is ground bearing or belt grip.
- The owner drives C and still names pivots and launches: A next. Or refuses matter leaving the
  server: B(i), priced on the host first.
