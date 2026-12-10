# Track contact slice 2: the landing plan (#354), 2026-12-10

Subject: the game's track physics on loose building pieces, game state only. A paper plan: nothing was built or
run. READ: a cited file or commit (mostly MEASURED there). DERIVED: arithmetic here on named inputs. MEASURED:
git read commands in this session. Main is `073a7f2fb`; slice 2's tip is `fff770f69` on the slice 2 lane branch;
the coarse bake's is `e8d5636cc`. REPORT is `track-contact-slice-2-2026-12-05.md`, SCALE
`rubble-mass-scaling-2026-12-07.md`, LOOK `coarse-chunks-look-2026-12-07.md`, TC `track-model/track-contact.md`.

## Decisions

**1. The guard holds for the pieces the solver carries, not for every mass.**
- *The scope's law.* Under a piece the solver is a spring of the piece's effective mass times ω²: 91 kN/m per kg
  on fixed ground, 22.7 on another loose piece (DERIVED from 48 and 24 Hz, READ REPORT §12); four fixes of that
  failed (READ, #354). So ρ = L / (em·ω²·t): a station's load L sinks a piece ρ of its thickness t, and at
  ρ = 1 the station lets go of it (§13's release). em is the least a station meets, one corner, 0.15 to 0.22 of
  the mass (DERIVED, boxes). #428's ceiling is not the edge: 26 kN per kg at this step (DERIVED, its form,
  h 5.208 ms) allows the fixture brick 101 kN against a 12.4 kN load (READ §10), and that brick is thrown.
- *The shipped range that must hold:* every piece a building cut at the buildings' cell yields, lone on fixed
  ground, from house_1's roof board (29.6 kg, 0.05 × 0.20 × 6.6 m) to hall_1's 827 kg brick chunk (READ
  `mass_kg` at `e8d5636cc`; extents DERIVED). The cell's reason names this limit (READ, its `BUILDING_PITCH_M`).
- *How the test reads it.* Fixture: `rubble_climb`'s house. The bake (its `ConstructionAsset`) gives each
  material's lightest chunk: `mass_kg`, and thickness and length from `hull`. The material
  (`SubstanceRegistry::shipped_static()`) gives density and friction. Each is a box of that mass, thickness and
  length on its largest face under `middle_station`, borne two ways: centred along the run; across it by one
  end, the rest outward (a quarter of its mass, DERIVED). No mass, ρ or asset name but the fixture's is in the
  test: ρ's edge for speed is two recorded runs, not a derivation.
- *What it asserts,* over 2 s at rest and 8 s of neutral pivot: the run bore on the piece by a law; its peak
  speed is at most three times the belt's (`TrackDrive`); it never sinks its own thickness. Believable: lying
  still (the owner, 2026-12-06, READ #354) to about the belt's speed, sunk a small part of its thickness.
  Absurd: several times the belt's speed, at three already nine times the energy the belt could give (DERIVED);
  sunk whole into rigid ground. The clause "moves its own length" and the 3.87 kg fixture brick go.

**2. Section 13 at the shipped masses: masonry is deep inside, boards sit on the edge.** ρ is DERIVED with L
12.4 kN; peaks are READ (§13, SCALE): one piece under a pivoting station, belt 0.236 m/s.

| Piece | ρ, fixed ground | ρ, loose support | Peak, m/s |
|---|---|---|---|
| fixture brick 3.87 kg, 70 mm; the same ×2 | 3.0; 1.5 | | released in 6 runs of 6: 3.1–4.5, one 0.88 |
| brick ×4, 15.5 kg | 0.76 | | held, sunk 64–69 mm: 1.00–1.19 |
| block 11.1 kg, 120 mm; block ×4; brick ×16 | 0.58; 0.15; 0.19 | | held: 0.42–0.52; 0.22–0.24; 0.23 |
| boards, 50 mm: house_1 29.6 kg; hall_1 41.8 kg | 0.37 by an end, 0.63 by a corner; 0.45 | 1.5–2.5; 1.8 | not run |
| lightest masonry: house_1 88.5 kg, hall_1 57.7 kg | 0.03; 0.04 | 0.13; 0.18 | not run |
| fir_1's lightest 9.4 kg, 74 mm; wall_brick_fine's 3.9 kg | 1.1; 2.4 | 4.5; 9.5 | not run |

- No run below ρ = 1 released (0 of 21) and every run above it did. The house's board lies between a measured
  pass (0.58) and a measured fail (0.76), and on a heap it is past 1: LOOK's drive on `fff770f69` has a board
  fastest in 9 of 12 starts, 7.36 m/s at most (READ). So a probe is needed: the guard's loop run wider, once,
  uncommitted. Three nudged starts (0, ±0.5 mm, §13's), both bearings, for (a) house_1's and hall_1's lightest
  chunk of each material, (b) fir_1's lightest, (c) house_1's board laid across two of its masonry chunks.
- **K1.** An (a) masonry run red (past three belt speeds, or sunk its thickness): slice 2 does not land. ρ says
  carried, so the reading is unexplained: trace it and return to design.
- **K2.** An (a) board run red: stop; no cap, damper or rule for one piece. The owner chooses: roofs built as
  sheets first (#340), or boards out of the range by the guard's stated decision (recommended: a cut adds no mass).
- **K3.** (c) held in all six runs: the derivation is wrong and LOOK's 7.36 m/s is unexplained, so trace a heap
  throw before landing. Thrown confirms a named limit. (b) only observes: a thrown fir piece goes to #341.

**3. What goes before landing** (one path).
- *The lane's history:* of 24 commits, 13 are the probe, three instruments and two option arms with their
  removals, and 5 are reports (MEASURED). None lands; their net on `src/` is `Face` and `facing` at `pub(crate)`.
- *REPORT's folder* (71 files, 7.4 MB, MEASURED; `throw_probe.rs`, `mutate.py`, and `ride/ride.jsonl` at
  2.6 MB, over the repository's file-size limit, READ `7cff55b39`) stays on the slice 2 lane branch.
- *The guard as committed:* red, its fixture brick, its lower clause. Nothing else: the tip's `src/` has no
  probe module, env read or `#[ignore]` (MEASURED, grep of the diff); the rejected arms live in prose only.

**4. The carry follows the coarse bake's merge, and is not a rebase.**
- *Order.* The guard's fixtures exist only in the coarse bake, and earlier heap readings are of another heap.
  *Conflicts.* The backlog alone: the one path the two lanes share, and the one of slice 2's 21 non-scratch
  paths that main's 40 commits since the base `7be3b6c2b` touch (MEASURED). So check the tip's files out by path.
- *Laws that meet with no shared line:* slice 2's zero law and `Laws::set` (`avian_ext/compliance.rs`) beside
  main's limiter, which takes nothing back in a relax solve (`reaction_bound.rs`); the tripwires over main's
  `avian_ext::narrow_phase`; the scorecard's heap rows, on about 63 pieces against 454 (READ LOOK): observations.

**5. Out of scope, each with its issue.**
- What a pressed piece or the soil under it gives, and boards thrown on heaps (ρ past 1): #428; the roof as it
  is built: #340. fir_1's own cut (9.4 to 72.6 kg, READ): #341. The own-cut proving arms (wall_brick_fine from
  3.9 kg, wall_boards' timber from 0.2 kg, READ) are instruments below the cell: named in TC, no issue.
- The cap law, a `StandIn` of untested stiffness (READ REPORT §4, §8): #354's second done-when item. The thread
  sent it to #378, which is closed; it is now #434, a sub-issue of #354.
- Four points a piece (a 6.6 m board is under-carried): TC's stand-in. Slices 3 to 5: the build design's 6.3 to
  6.5 (#411 for the account). The reach's hosted price and the driven tank's island: #314, #379. Roll kick: #420.

## The builder's steps

1. **Wait** for the coarse bake on main. *Check:* `git diff --name-only 7be3b6c2b main` lists no step 2 path.
2. **Carry**, in a bay at main's tip: `git checkout fff770f69 --` the 20 paths that
   `git diff --name-only 7be3b6c2b fff770f69` lists outside `.agents/scratch/` and the backlog; write
   `driving-22`'s narrowed row by hand. *Check:* `git diff fff770f69` over them is empty; no scratch is staged.
3. **Gate the carry** before any edit: fmt check, CI clippy, the targeted tests of `track`, `headless_test`,
   `avian_ext`, `debris`, `tests::avian_{compliant_contact,step_instants,reaction_bound}` and the tree guards.
   *Check:* green but the held guard; a red `contact_law_roll_kick_decays` is #420's recorded bound, not tuned.
4. **The guard and the probe** (decisions 1 and 2). *Check:* the report's table holds, per run, the peak against
   the belt's, the deepest sink against the thickness and any release; K1 to K3 answered. Stop at a kill line.
5. **The guard's mutant:** Avian's contact frequency factor halved in `net::physics::extensions` (the inverse of
   `3a50d4ec9`): ω² quarters, the board's ρ is 1.5 to 2.5 (DERIVED). *Check:* its red line in the commit; reverted.
6. **The broad-phase peak:** one step of 17,052 and 17,100 candidates against main's 1,638 and 2,778 (READ
   REPORT §3), untraced: behaviour of the change that nobody can explain. Three starts of creep and straight
   with `4cbee357d`'s counts, uncommitted. *Check:* the report names what that step did (first suspect, to
   check: a thaw wave, as `debris::freeze::Reach` reads the run's margin) or shows none. Unexplained, it blocks.
7. **#409's re-take:** `park_on_pieces`, "pile ahead, 0.6 throttle", three nudged trajectories. *Check:* three
   readings beside the 0.22 m RMS reference (READ #409); #409 closes or stays.
8. **Prose:** TC's known differences gain the carried range (the law, ρ, what ships outside it); its "(#354)"
   and "#378" citations name open issues or go. *Check:* `doc_citations` green; no backlog row names a carried path.
9. **Report and commit** on the lane, no push: the probe's table, steps 5 to 7, and the scorecard card's rubble
   rows against main's, once, as observations. *Check:* `git log main..HEAD` holds no instrument commit.

## Gates

- The builder's: step 3's commands green with the new guard; K1 to K3 clear; step 6 answered.
- The orchestrator's: the six lenses over the lane's commits, then the merge, where #354 closes.
- After the merge, never before: the hosted step price; the owner's drive over a heap and a felled fir.

## Residual risks

- K2 may fire: the house's board borne by a corner, at ρ 0.63, sits between the measured pass and fail.
- After landing, boards on heaps, fir slivers and the proving arms are still thrown now and then: named, not
  fixed. The owner drove LOOK's build, where the boards already were (READ `f0b8bce13`).
- The guard is a lone piece on flat fixed ground, one start a case; heaps are judged by eye. ρ rests on one
  tank's station load and box shapes. The reach's island (0.95 to 3.1 times main's, READ #354) is unpriced hosted.
- The lane's evidence is on a local branch only: deleting that branch loses REPORT's cited files.
