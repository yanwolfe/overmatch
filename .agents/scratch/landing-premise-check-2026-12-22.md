# Check of the energy bound for landings (E)

Subject: the game's building-destruction model, game state only. An independent read of
`landing-premise-2026-12-22.md`, with short runs of its bench. No cargo, nothing run in the game.
**Verdict: build it, with the three changes below.** Where this note and the design differ, this one wins.

## Changes the builder makes

1. **The struck chunk's own loss (`m_own`) comes from the solver, per point.** The design's section 2
   writes it as `v/J - w_part`, which is the other side's mobility only for a single contact. MEASURED
   on the 12 fence boards landing flat from 3 m: the bench gives `Eb` = 0, the written formula 177 to
   199 J of 527 and a field up to 0.80 of strength. Use `w_other = 1/effective_mass - w_part` per point,
   then solve each struck chunk's patches together, as the bench's `own_energy` does; a sum per patch
   counts a chunk lying on two bricks twice.
2. **Impact momentum must not leak into the press.** READ, `landings()` in `src/debris/crumble.rs`:
   `struck = min(effective_mass * closing, moved)`, and the rest of the impulse and all friction become a
   press that E never scales. MEASURED: in a two-end landing 0.51 to 0.53 of the blow counts as struck.
   Take the blow from the group's joint plastic stop (`W J = v` over its striking points, capped by
   `moved`) and keep only the remainder as press; decide friction the same way. Main has this leak too,
   so whether masonry moves must be measured again.

   | Two ends across bricks, field over strength | Drop | Press alone | Game's split, E | Bench E | Reference B |
   |---|---|---|---|---|---|
   | Fence board 0 | 0.5 m | 0.93 | 1.19 | 0.39 | 0.50 |
   | 16.6 m hall timber | 0.5 m | 0.73 | 1.01 | 0.40 | 0.58 |
   | 16.6 m hall timber | 3 m | 1.79 | 2.47 | 0.98 | 1.37 |

   MEASURED. A 0.5 m drop can cut under the game's split, against the design's claim.
3. **Find `lambda` before any verdict, per connected fragment.** READ: `Assessment::landing` solves a part
   graph and several sets in parallel, and `Kernel::hold` opens faces inside its own loop. Solve the
   knocks alone, sum `U1` over the part graph and the sets, scale, then call `hold` unchanged. DERIVED:
   the 6.5 % cost holds for one 49-chunk set and leaves out the part-graph solve and the wait between sets.

Also: use the hull tensor for the struck chunk (DERIVED: the kernel's equal-volume sphere has about a
tenth of a 1.6 m beam length's inertia). Assert that `Eb` is non-negative within rounding rather than
clamping it. The design's section 7 fallback stays prose, never a switch.

## What holds, and its limits

- DERIVED: the square root, the closed form, and scaling only the knock are right.
- Two moving parts each claim their own `Eb`: two like boards crossing claim about 133 % of the
  collision's energy (DERIVED). Accepted, but it is not conservation.
- Blows in successive ticks each start from an unstrained piece, as on main.
- The reference shares E's stiffness, strengths, chunking and contact, so it cannot test those.
- The bench strikes timber only at its middle. MEASURED at 40 km/h elsewhere: a 6.6 m rafter struck at
  0.2 of its length reads 0.82 against the reference's 1.10, so E misses some cuts near the ends.
- Three of the four 5 m, three-length cases stay whole at 40 km/h where the reference cuts: a limit of
  the 1.6 m pitch.

## First in-game test, before any timber is baked in lengths

One five-length fence board, face down, through the real solver and `crumble_landings`, logging `struck`,
`moved`, press, `Eb`, `U1` and `lambda`:

- flat from 3 m: `Eb` about 0, nothing cuts;
- two ends on bricks from 0.5 m: nothing cuts, and the press is no more than the board's weight explains;
- middle across a brick from 3 m: it cuts.

If either of the first two fails, stop: the inputs are still wrong.
